#[path = "../mcp_gateway.rs"]
mod mcp_gateway;
#[path = "../mcp_icons.rs"]
mod mcp_icons;
#[path = "../mcp_r16.rs"]
mod mcp_r16;
#[path = "../mcp_state.rs"]
mod mcp_state;
#[path = "../opencode_go_r27.rs"]
mod opencode_go_r27;
#[path = "../opencode_serve.rs"]
mod opencode_serve;
#[path = "../opencode_usage_r26.rs"]
mod opencode_usage_r26;
#[path = "../pet_tool.rs"]
mod pet_tool;
#[path = "../tools_table.rs"]
mod tools_table;
#[path = "../preview.rs"]
mod preview;
#[path = "../live_cards.rs"]
mod live_cards;
include!("tools.rs");
include!("automation.rs");
include!("other.rs");
