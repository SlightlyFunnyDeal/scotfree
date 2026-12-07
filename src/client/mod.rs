//! What every interface of the retirement planner shares over the engine,
//! and draws in its own way: the words a plan is said in, the
//! load-and-validate gate, and where plan files are kept.

pub mod actions;
pub mod codec;
pub mod compare;
pub mod draft;
#[cfg(not(target_arch = "wasm32"))]
pub mod environment;
pub mod estimate;
pub mod files;
pub mod forms;
pub mod issues;
pub mod ladder;
pub mod ledger;
pub mod metric;
pub mod overview;
pub mod present;
pub mod replies;
pub mod searches;
pub mod session;
pub mod setup;
pub mod statement;
pub mod store;
pub mod table;
pub mod tax_tables;
pub mod unopened;
