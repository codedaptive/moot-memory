//! The counts an estate status reports, taken by SQL COUNT through the row
//! store instead of by loading rows. Loading every drawer to count them would
//! cost O(estate) per call.

mod drawer_status_counts;
mod kg_fact_status_counts;

pub use self::drawer_status_counts::DrawerStatusCounts;
pub use self::kg_fact_status_counts::KGFactStatusCounts;
