//! The whole server from the outside: boards, phones and the owner's computer
//! talk to the real program over HTTP.
//!
//! `TP_TEST_SERVER=<program>` runs the same tests against another build.

mod board;
mod computers;
mod diagnostic;
mod lab;
mod pairing;
mod phone;
mod world;
