//! HyCAD 640f89b 的运行时观测，运行步骤见 docs/UPGRADE.md。
//! 只在内存中读写 DXF。输出供前后对照，不能以探针运行成功判定功能合格。
use cadcraft_engine::select;
use hycad_runtime::{CadRuntime, ProjectionUpdate, doc, geom::Vec2, handle, parse_snapshot};
use serde_json::json;
use std::fmt::Write;

fn line(r: &mut CadRuntime, a: [f64; 2], b: [f64; 2]) -> String {
    r.execute("line", &json!({"points": [a, b]}))
        .unwrap()
        .result["handles"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

// 模拟宿主收到写入成功回执，并独立读取交付字节。
fn inspect_save(r: &mut CadRuntime, stage: &str) {
    let ticket = r.prepare_save(hycad_runtime::SavePurpose::Save);
    let dirty = r.is_dirty();
    let bytes = match r.export_dxf() {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("{stage} 保存被拒绝 {error}，dirty={}", r.is_dirty());
            return;
        }
    };
    r.finish_save(ticket.unwrap(), true);
    let mut reopened = CadRuntime::new();
    reopened.open_dxf(&bytes, "copy.dxf").unwrap();
    let drawing = reopened.drawing().unwrap();
    let model: Vec<_> = drawing
        .model
        .iter()
        .map(|e| (e.kind.type_name(), e.kind.grips().first().copied()))
        .collect();
    let block = drawing
        .block("B")
        .and_then(|b| b.entities.iter().next())
        .and_then(|e| e.kind.grips().first().copied());
    println!(
        "{stage} 模型={model:?}，块内起点={block:?}，dirty={dirty} → {}",
        r.is_dirty()
    );
}

#[test]
fn block_save() {
    for mode in ["bedit", "refedit"] {
        let mut r = CadRuntime::new();
        let h = line(&mut r, [0., 0.], [10., 0.]);
        r.execute("block", &json!({"name":"B", "base":[0,0], "handles":[h]}))
            .unwrap();
        line(&mut r, [100., 0.], [110., 0.]);
        inspect_save(&mut r, "原图");
        let edit = r.execute(mode, &json!({"name":"B"})).unwrap();
        if mode == "refedit" {
            r.execute(
                "move",
                &json!({"handles":edit.result["working"], "delta":[10,20]}),
            )
            .unwrap();
        }
        inspect_save(&mut r, mode);
        let close = if mode == "bedit" {
            "bclose"
        } else {
            "refclose"
        };
        r.execute(close, &json!({"save":true})).unwrap();
        inspect_save(&mut r, close);
    }
}

#[test]
fn layout_projection() {
    let mut r = CadRuntime::new();
    r.take_projection().unwrap();
    for input in ["LAYOUT", "Set", "Layout1", "LINE", "0,0", "10,0", ""] {
        let outcome = r.text(input).unwrap();
        let change = match r.take_projection().unwrap() {
            Some(ProjectionUpdate::Delta(d)) => format!("新增 {}", d.added.len()),
            Some(ProjectionUpdate::Replace(g)) => format!("全量 {}", g.entities.len()),
            Some(ProjectionUpdate::Layers(_)) => "图层锁定".into(),
            Some(ProjectionUpdate::Redraw) => "重绘".into(),
            None => "无".into(),
        };
        println!(
            "{input:?} {:?}，投影={change}，提示={:?}",
            outcome.kind, outcome.message
        );
    }
    let drawing = r.drawing().unwrap();
    println!(
        "模型={}，布局={}，全量投影={}，拾取={}",
        drawing.model.len(),
        drawing.layout("Layout1").unwrap().entities.len(),
        r.geometry().unwrap().entities.len(),
        r.pick(Vec2::new(5., 0.), 0.1).len()
    );
    println!("PLOT 错误={:?}", r.execute("plot", &json!({})).err());
}

#[test]
fn rotated_window() {
    let mut r = CadRuntime::new();
    let inside = line(&mut r, [45., 0.], [50., 0.]);
    let outside = line(&mut r, [0., 95.], [0., 100.]);
    r.set_viewport(800., 600., Vec2::ZERO, 600., std::f64::consts::FRAC_PI_4)
        .unwrap();
    let corners = [[340., 200.], [460., 200.], [460., 400.], [340., 400.]]
        .map(|[x, y]| r.screen_to_world(Vec2::new(x, y)).unwrap());
    let [a, _, b, _] = corners;
    // 按当前空闲框选的 worldX 判断方向，与手动传入四角的核心窗口多边形对照。
    let current: Vec<_> = r
        .select_window(a, b, b.x <= a.x)
        .into_iter()
        .map(|id| handle(id).unwrap().hex())
        .collect();
    let polygon: Vec<_> =
        select::select_polygon(r.drawing().unwrap(), &doc::Space::Model, &corners, false)
            .iter()
            .map(|h| h.hex())
            .collect();
    println!("框内={inside}，框外={outside}，两角={current:?}，四角={polygon:?}");
}

#[test]
fn lock_layers() {
    let mut r = CadRuntime::new();
    r.open_dxf(include_bytes!("../../test_colors.dxf"), "test_colors.dxf")
        .unwrap();
    r.take_projection().unwrap();
    let names: Vec<_> = r
        .drawing()
        .unwrap()
        .layers
        .iter()
        .filter(|l| !l.locked)
        .map(|l| l.name.clone())
        .collect();
    let mut full = 0;
    // 逐层调用与当前 toggleAllLayersLock 相同的领域操作，每次均消费投影。
    for name in &names {
        r.edit_layer(name, |l| l.locked = true).unwrap();
        if matches!(
            r.take_projection().unwrap(),
            Some(ProjectionUpdate::Replace(_))
        ) {
            full += 1;
        }
    }
    let revision = r.revision();
    r.undo().unwrap();
    let remaining = r
        .drawing()
        .unwrap()
        .layers
        .iter()
        .filter(|l| l.locked)
        .count();
    let mut undos = 1;
    while r.can_undo() {
        r.undo().unwrap();
        undos += 1;
    }
    println!(
        "图层={names:?}，版本={revision}，全量={full}，撤销一次仍锁定={remaining}，共撤销={undos}"
    );
}

#[test]
fn open_snapshot_size() {
    let mut source = String::from("0\nSECTION\n2\nENTITIES\n");
    for i in 0..64_000 {
        writeln!(source, "0\nLINE\n8\n0\n10\n0\n20\n{i}\n11\n100\n21\n{i}").unwrap();
    }
    source.push_str("0\nENDSEC\n0\nEOF\n");
    let (bytes, geometry) = parse_snapshot(source.as_bytes()).unwrap();
    let mut r = CadRuntime::new();
    r.open_snapshot(&bytes, "synthetic.dxf").unwrap();
    println!(
        "DXF={} B，快照={} B，投影={}，重开模型={}",
        source.len(),
        bytes.len(),
        geometry.entities.len(),
        r.drawing().unwrap().model.len()
    );
}
