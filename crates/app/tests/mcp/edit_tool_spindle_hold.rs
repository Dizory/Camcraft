//! #6878: the spindle hold rides the `ChangeTool` command. A tool edit
//! that states a speed above the mounted machine's spindle maximum lands
//! at that maximum, and the note says so - in the `edit_tool` reply and in
//! the stored tool. The GUI tool row and the MCP store the same speed for
//! the same input on the same machine.
//! Provenance: our own command and its MCP contract.
//!
//! Gate map: covers app::mcp (edit_tool), app::commands::tool (ChangeTool).

use super::Client;
use serde_json::json;

const MACHINE: &str = "Tormach 770MX (ML)";

/// The 3 mm end mill at `rpm`, in the shape the `add_tool` tests state.
fn end_mill(rpm: f64) -> serde_json::Value {
    json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0,
        "nose_radius": 0.0, "width": 0.0, "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0,
        "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum", "rpm": rpm,
        "feed": 900.0, "tool_material": "carbide", "flutes": 2
    })
}

#[test]
fn spindle_hold_edit_tool_stores_the_held_speed_and_says_so() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    c.ok("add_tool", json!({ "name": "Fast", "definition": end_mill(8_000.0) }));
    let r = c.ok("edit_tool", json!({ "name": "Fast", "patch": { "rpm": 12_000.0 } }));
    assert_eq!(r["definition"]["rpm"], json!(10_000.0), "the edit stores the held speed: {r}");
    assert!(
        r["note"].as_str().is_some_and(|n| n.contains("held to the machine's maximum 10000")),
        "the reply's note says the speed was held: {r}"
    );
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("10000") && !job.contains("12000"), "the program runs the held speed: {job}");
    // One undo restores the stated speed: the hold leaves no trace behind.
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({})).to_string();
    assert!(job.contains("8000"), "one undo restores the stated speed: {job}");
}

#[test]
fn spindle_hold_the_command_path_stores_the_same_speed() {
    // The GUI tool row drives this one constructor (the state's execution
    // arm runs `ChangeTool::new`), so this is the command path the MCP path
    // is compared with: the same input on the same machine stores the same
    // speed on both.
    use camcraft_app::commands::{AddTool, ChangeTool, History, LoadMachine};
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::tools::catalog;
    use camcraft_app::world::new_world;

    let world = new_world();
    let mut h = History::default();
    let machine = Machine { model: "HoldMill".into(), spindle_max: Some(10_000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "hold.mch".into(), Some(machine)).expect("machine"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("add"));
    let cmd = ChangeTool::new(&world, "EM-0400-2FL", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit");
    h.execute(&world, cmd);
    let entity = model::find_by_name(&world, "EM-0400-2FL").expect("tool");
    let stored = model::tool_of(&world, &entity).expect("definition");
    assert_eq!(stored.rpm, 10_000.0, "the command path stores the held speed, as the MCP path does");
}

#[test]
fn spindle_hold_inside_the_maximum_and_without_a_machine_stay_as_stated() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": MACHINE }));
    c.ok("add_tool", json!({ "name": "Inside", "definition": end_mill(8_000.0) }));
    let r = c.ok("edit_tool", json!({ "name": "Inside", "patch": { "rpm": 9_000.0 } }));
    assert_eq!(r["definition"]["rpm"], json!(9_000.0), "inside the maximum the speed stays as stated: {r}");
    assert!(r["note"].is_null(), "no hold, no note: {r}");
    // No machine: no maximum to hold to. The machine check still holds the post.
    let mut bare = Client::new();
    bare.ok("add_tool", json!({ "name": "Loose", "definition": end_mill(12_000.0) }));
    let r = bare.ok("edit_tool", json!({ "name": "Loose", "patch": { "rpm": 12_000.0 } }));
    assert_eq!(r["definition"]["rpm"], json!(12_000.0), "no machine, no hold: {r}");
    assert!(r["note"].is_null(), "{r}");
}

#[test]
fn spindle_hold_a_machine_without_a_usable_maximum_is_no_hold() {
    use camcraft_app::commands::{AddTool, ChangeTool, History, LoadMachine};
    use camcraft_app::machine::Machine;
    use camcraft_app::model;
    use camcraft_app::tools::catalog;
    use camcraft_app::world::new_world;

    // A machine that states no maximum, and one whose maximum floors to 0:
    // the speed stays as stated; the machine check still holds such a post.
    for max in [None, Some(0.5)] {
        let world = new_world();
        let mut h = History::default();
        let machine = Machine { model: "OddMill".into(), spindle_max: max, ..Default::default() };
        h.execute(&world, LoadMachine::new(&world, "odd.mch".into(), Some(machine)).expect("machine"));
        let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool.clone()).expect("add"));
        let cmd = ChangeTool::new(&world, "EM-0400-2FL", camcraft_app::tools::Tool { rpm: 12_000.0, ..tool }).expect("edit");
        h.execute(&world, cmd);
        let entity = model::find_by_name(&world, "EM-0400-2FL").expect("tool");
        let stored = model::tool_of(&world, &entity).expect("definition");
        assert_eq!(stored.rpm, 12_000.0, "max {max:?}: no usable maximum, the speed stays as stated");
    }
}