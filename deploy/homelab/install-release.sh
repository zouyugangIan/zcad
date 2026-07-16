#!/usr/bin/env bash
set -euo pipefail

if [[ "$(id -u)" -ne 0 ]]; then
    echo "error: run this installer as root (normally through sudo)" >&2
    exit 1
fi

archive="${1:-}"
enable_collaboration="false"
if [[ "${2:-}" == "--enable-collaboration" ]]; then
    enable_collaboration="true"
fi
if [[ -z "$archive" || ! -f "$archive" ]]; then
    echo "usage: sudo $0 /path/to/hycad-<version>-linux-x86_64.tar.gz [--enable-collaboration]" >&2
    exit 1
fi

archive="$(readlink -f "$archive")"
checksum_file="$archive.sha256"
if [[ ! -f "$checksum_file" ]]; then
    echo "error: archive checksum is missing: $checksum_file" >&2
    exit 1
fi

archive_dir="$(dirname "$archive")"
archive_name="$(basename "$archive")"
archive_digest="$(sha256sum "$archive" | cut -d' ' -f1)"
(
    cd "$archive_dir"
    sha256sum -c "$(basename "$checksum_file")"
)

top_dir="$(tar -tzf "$archive" | sed -n '1{s#/.*##;p}')"
if [[ ! "$top_dir" =~ ^hycad-[A-Za-z0-9._+-]+-linux-x86_64-(musl|gnu)$ && ! "$top_dir" =~ ^hycad-[A-Za-z0-9._+-]+-linux-x86_64$ ]]; then
    echo "error: unexpected archive layout: $top_dir" >&2
    exit 1
fi
while IFS= read -r archive_path; do
    if [[ "$archive_path" != "$top_dir" && "$archive_path" != "$top_dir/"* ]]; then
        echo "error: archive entry escapes release directory: $archive_path" >&2
        exit 1
    fi
    if [[ "/$archive_path/" == *"/../"* ]]; then
        echo "error: archive entry contains parent traversal: $archive_path" >&2
        exit 1
    fi
done < <(tar -tzf "$archive")

install_root="/opt/hycad"
release_root="$install_root/releases"
release_dir="$release_root/$top_dir-${archive_digest:0:12}"
staging_dir="$release_root/.incoming-$top_dir-$$"
current_link="$install_root/current"
previous_release=""

cleanup() {
    rm -rf "$staging_dir"
}
trap cleanup EXIT

if [[ -L "$current_link" ]]; then
    previous_release="$(readlink -f "$current_link")"
fi

if ! getent group hycad >/dev/null; then
    groupadd --system hycad
fi
if ! id hycad >/dev/null 2>&1; then
    useradd --system --gid hycad --home-dir /var/lib/hycad \
        --create-home --shell /usr/sbin/nologin hycad
fi

install -d -o root -g root -m 0755 "$install_root" "$release_root"
install -d -o root -g hycad -m 0750 /etc/hycad
install -d -o hycad -g hycad -m 0750 /var/lib/hycad
rm -rf "$staging_dir"
mkdir -p "$staging_dir"
tar --no-same-owner --no-same-permissions -xzf "$archive" -C "$staging_dir"
(
    cd "$staging_dir/$top_dir"
    sha256sum -c SHA256SUMS
)

if [[ -e "$release_dir" ]]; then
    rm -rf "$staging_dir/$top_dir"
else
    mv "$staging_dir/$top_dir" "$release_dir"
    chown -R root:root "$release_dir"
    chmod -R a-w "$release_dir"
fi

install -m 0644 "$release_dir/systemd/hycad-web.service" /etc/systemd/system/hycad-web.service
install -m 0644 "$release_dir/systemd/hycad-collaboration.service" /etc/systemd/system/hycad-collaboration.service
if [[ ! -e /etc/hycad/hycad-web.env ]]; then
    install -m 0640 -o root -g hycad "$release_dir/config/hycad-web.env.example" /etc/hycad/hycad-web.env
fi
if [[ ! -e /etc/hycad/hycad-collaboration.env ]]; then
    install -m 0640 -o root -g hycad "$release_dir/config/hycad-collaboration.env.example" /etc/hycad/hycad-collaboration.env
fi

next_link="$install_root/.current-$top_dir-$$"
ln -s "$release_dir" "$next_link"
mv -Tf "$next_link" "$current_link"

systemctl daemon-reload
systemctl enable hycad-web.service >/dev/null
systemctl restart hycad-web.service

health_check() {
    local scheme="http"
    local curl_tls_args=()
    local wget_tls_args=()
    local port="3100"
    local tls_cert=""
    local tls_key=""
    if [[ -r /etc/hycad/hycad-web.env ]]; then
        port="$(sed -n 's/^PORT=//p' /etc/hycad/hycad-web.env | tail -n1)"
        tls_cert="$(sed -n 's/^TLS_CERT=//p' /etc/hycad/hycad-web.env | tail -n1)"
        tls_key="$(sed -n 's/^TLS_KEY=//p' /etc/hycad/hycad-web.env | tail -n1)"
    fi
    if [[ ! "$port" =~ ^[0-9]+$ ]]; then
        echo "error: invalid PORT in /etc/hycad/hycad-web.env: $port" >&2
        return 1
    fi
    if [[ -n "$tls_cert" && -n "$tls_key" && -f "$tls_cert" && -f "$tls_key" ]]; then
        scheme="https"
        curl_tls_args=(--insecure)
        wget_tls_args=(--no-check-certificate)
    fi
    if command -v curl >/dev/null 2>&1; then
        curl "${curl_tls_args[@]}" --fail --silent --show-error --max-time 5 \
            "$scheme://127.0.0.1:$port/" >/dev/null
    elif command -v wget >/dev/null 2>&1; then
        wget "${wget_tls_args[@]}" -q -T 5 -O /dev/null \
            "$scheme://127.0.0.1:$port/"
    else
        echo "error: curl or wget is required for the deployment health check" >&2
        return 1
    fi
}

healthy="false"
for _ in 1 2 3 4 5; do
    if health_check; then
        healthy="true"
        break
    fi
    sleep 1
done

if [[ "$healthy" != "true" ]]; then
    echo "error: health check failed; rolling back" >&2
    systemctl status hycad-web.service --no-pager >&2 || true
    journalctl -u hycad-web.service -n 50 --no-pager >&2 || true
    if [[ -n "$previous_release" && -d "$previous_release" ]]; then
        rollback_link="$install_root/.rollback-$$"
        ln -s "$previous_release" "$rollback_link"
        mv -Tf "$rollback_link" "$current_link"
        systemctl restart hycad-web.service
    else
        systemctl stop hycad-web.service
    fi
    exit 1
fi

if [[ "$enable_collaboration" == "true" ]]; then
    systemctl enable hycad-collaboration.service >/dev/null
    systemctl restart hycad-collaboration.service
fi

echo "Installed: $release_dir"
echo "Current:   $(readlink -f "$current_link")"
systemctl --no-pager --full status hycad-web.service | sed -n '1,12p'
