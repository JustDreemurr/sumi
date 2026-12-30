//! From src-tauri, run `cargo run --offline --locked --example export_graphs > graphs.json`.
//! Feed the resulting JSON to the browser test's get_effect_graph bridge.
use std::collections::BTreeMap;
use sumi_lib::{chain::EFFECT_COUNT, shaders::wire_graph_for_kind};

fn main() -> serde_json::Result<()> {
    let graphs: BTreeMap<_, _> = (0..EFFECT_COUNT)
        .map(|kind| (kind, wire_graph_for_kind(kind)))
        .collect();
    serde_json::to_writer(std::io::stdout().lock(), &graphs)
}
