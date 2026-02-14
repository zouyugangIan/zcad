self.onmessage = (event: MessageEvent<{ ids: number[]; query: string }>) => {
  const { ids, query } = event.data;
  const filtered = !query
    ? ids
    : ids.filter((id) => String(id).includes(query.trim()));

  self.postMessage({
    ids: filtered,
    source: "worker"
  });
};

export {};
