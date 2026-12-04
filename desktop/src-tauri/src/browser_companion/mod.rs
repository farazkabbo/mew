//! Browser companion boundary: wire schema, authenticated peers, pairing and installation.
//! Native capture/input policy remains in screen/mac; none of these modules grants it.
pub(crate) mod auth;
pub(crate) mod install;
pub(crate) mod protocol;
pub(crate) mod server;
