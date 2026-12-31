use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::util::timer_name::NameParts;

struct ShownName {
    parts: NameParts,
    applied_by_bot: bool,
}

#[derive(Default)]
struct Memory {
    last: HashMap<String, ShownName>,
    failures: HashMap<String, String>,
}

#[derive(Default)]
pub struct NameMemory {
    memory: Mutex<Memory>,
}

impl NameMemory {
    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn observe(&self, connection_id: &str, current: NameParts) -> bool {
        let mut memory = self.lock();
        if let Some(last) = memory.last.get(connection_id)
            && last.parts == current
        {
            return last.applied_by_bot;
        }
        memory.last.insert(
            connection_id.to_owned(),
            ShownName {
                parts: current,
                applied_by_bot: false,
            },
        );
        false
    }

    pub fn is_shown(&self, connection_id: &str, expected: &NameParts) -> bool {
        self.lock()
            .last
            .get(connection_id)
            .is_some_and(|last| &last.parts == expected)
    }

    pub fn applied(&self, connection_id: &str, name: NameParts) {
        let mut memory = self.lock();
        memory.last.insert(
            connection_id.to_owned(),
            ShownName {
                parts: name,
                applied_by_bot: true,
            },
        );
        memory.failures.remove(connection_id);
    }

    pub fn is_new_failure(&self, connection_id: &str, failure: String) -> bool {
        let mut memory = self.lock();
        let repeated = memory.failures.get(connection_id) == Some(&failure);
        memory.failures.insert(connection_id.to_owned(), failure);
        !repeated
    }

    pub fn forget(&self, connection_id: &str) {
        let mut memory = self.lock();
        memory.last.remove(connection_id);
        memory.failures.remove(connection_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_rename_clears_the_previous_timer_marker() {
        let names = NameMemory::default();
        let name = |first: &str| NameParts {
            first_name: first.into(),
            last_name: None,
        };
        names.applied("a", name("Lumi [10:00]"));
        assert!(names.observe("a", name("Lumi [10:00]")));
        assert!(!names.observe("a", name("Pix")));
        assert!(!names.observe("a", name("Lumi [10:00]")));
        assert!(names.is_shown("a", &name("Lumi [10:00]")));
        names.forget("a");
        assert!(!names.is_shown("a", &name("Lumi [10:00]")));
    }
}
