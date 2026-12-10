use super::Counts;

impl Counts {
    /// Rows whose access the run wrote, across the three tables. Excludes the
    /// S-41 observation counts, which do not cause writes.
    pub fn total(&self) -> usize { self.drawers + self.kg_facts + self.tunnels }
}
