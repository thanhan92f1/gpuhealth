//! `gpuhealth` checks the health of NVIDIA GPUs from `nvidia-smi -q -x`
//! output and NVRM Xid lines in the kernel log.
//!
//! The pipeline is: [`smi::parse`] turns the XML into a typed log,
//! [`summary::summarize`] reduces each GPU to normalised numbers,
//! [`report::build`] runs every check from [`checks`] and [`output`]
//! renders the result as text, JSON, a Nagios plugin line or a Prometheus
//! textfile.

pub mod checks;
pub mod output;
pub mod report;
pub mod severity;
pub mod smi;
pub mod summary;
pub mod values;
pub mod xid;

pub use checks::{Config, Finding};
pub use report::Report;
pub use severity::Severity;
