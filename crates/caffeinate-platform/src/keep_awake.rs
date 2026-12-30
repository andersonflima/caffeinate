use caffeinate_core::{Hold, KeepAwake};

/// Keep-awake backend on top of the `keepawake` crate.
///
/// On Windows the execution state belongs to the calling thread, so this must
/// be created, applied and dropped on one long-lived thread.
pub struct OsKeepAwake {
    current: Option<keepawake::KeepAwake>,
    applied: Hold,
}

impl Default for OsKeepAwake {
    fn default() -> Self {
        Self::new()
    }
}

impl OsKeepAwake {
    pub fn new() -> Self {
        Self {
            current: None,
            applied: Hold::default(),
        }
    }

    /// What is held right now.
    pub fn applied(&self) -> &Hold {
        &self.applied
    }

    fn create(hold: &Hold, display: bool) -> Result<keepawake::KeepAwake, String> {
        keepawake::Builder::default()
            .idle(hold.system)
            .display(display)
            .reason(format!("Caffeinate: {}", hold.reason))
            .app_name("Caffeinate")
            .app_reverse_domain("com.andersonflima.caffeinate")
            .create()
            .map_err(|e| e.to_string())
    }
}

impl KeepAwake for OsKeepAwake {
    fn apply(&mut self, hold: &Hold) -> Result<(), String> {
        if !hold.system && !hold.display {
            self.current = None;
            self.applied = Hold::default();
            return Ok(());
        }
        // Create the new hold before dropping the old one so there is no gap.
        let next = match Self::create(hold, hold.display) {
            Ok(next) => (next, hold.clone()),
            // Linux: the session may lack org.freedesktop.ScreenSaver; keep at
            // least the system hold rather than nothing.
            Err(e) if hold.display => {
                let fallback = Self::create(hold, false).map_err(|e2| format!("{e}; {e2}"))?;
                (
                    fallback,
                    Hold {
                        display: false,
                        ..hold.clone()
                    },
                )
            }
            Err(e) => return Err(e),
        };
        self.current = Some(next.0);
        self.applied = next.1;
        Ok(())
    }
}
