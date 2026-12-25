//! Exercise the conversation tool through the demo provider, including its real access check.
mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn drawing(action: &str) -> Value {
    let moods: Value = PET_MOODS.iter().map(|k| (k.to_string(), json!(vec!["....aaaa...."; PET_ROWS]))).collect();
    json!({"action":action, "name":"Fox", "palette":{"a":"#ffaa00","s":"#774411","c":"#ff3333"}, "moods":moods})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creating_a_pet_needs_edit_access_and_safe_new_art() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let check = drawing("check");
    let draw = drawing("create");
    let plan = format!("tool: pet {check}\ntool: pet {draw}");
    let tid = c.create_thread(create(None, Access::Plan, &plan)).await.unwrap();
    ev.until_idle(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let reply = d.entries.iter().find_map(|e| if let Entry::Agent(a) = e { Some(&a.text) } else { None }).unwrap();
    assert!(reply.contains("Drawing checked") && reply.contains("does not allow creating a composer pet"), "{reply}");
    assert!(c.call::<PetList>(Empty {}).await.unwrap().pets.is_empty());

    let mut calls = vec![];
    for key in ["id", "path", "sheet", "url", "by", "use"] {
        let mut invalid = draw.clone();
        invalid[key] = json!("../bad");
        calls.push(invalid);
    }
    let mut grid = draw.clone();
    grid["moods"]["fail"][0] = json!("...<script>.");
    let mut colour = draw.clone();
    colour["palette"]["a"] = json!("url(x)");
    let mut nested = draw.clone();
    nested["palette"]["extra"] = json!(true);
    let mut reserved = draw.clone();
    reserved["name"] = json!("Mochi");
    let mut duplicate = draw.clone();
    duplicate["name"] = json!("fOX");
    calls.extend([grid, colour, nested, reserved, draw, duplicate, json!({"action":"delete","name":"Fox"})]);
    let words = calls.iter().map(|v| format!("tool: pet {v}")).collect::<Vec<_>>().join("\n");
    let tid = c.create_thread(create(None, Access::AcceptEdits, &words)).await.unwrap();
    let events = ev.until_idle(&tid).await;
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Pet(_))).count(), 1);
    let pets = c.call::<PetList>(Empty {}).await.unwrap().pets;
    assert_eq!(pets.len(), 1);
    let pet = &pets[0].pet;
    assert_eq!(pet.name, "Fox");
    assert_eq!(pet.by, "agent");
    assert!(pet.id.starts_with("pet-") && pet.sheet.is_none() && check_pet(pet).is_empty());
}
