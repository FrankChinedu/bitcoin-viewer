// Each module maps to a dashboard section.
// Declaring them here makes them visible to main.rs via `routes::network::handler`.
pub mod blockchain;
pub mod explorer;
pub mod network;
pub mod supply;
pub mod utxo;
