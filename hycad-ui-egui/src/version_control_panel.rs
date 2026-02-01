//! Version control panel for Git-like version management
//!
//! Displays commit history, branches, and provides version control operations.

use egui::{Color32, RichText, Ui};

/// Commit information for display
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub id: String,
    pub short_id: String,
    pub message: String,
    pub author: String,
    pub timestamp: u64,
    pub is_head: bool,
}

impl CommitInfo {
    /// Create a new commit info
    pub fn new(id: String, message: String, author: String, timestamp: u64, is_head: bool) -> Self {
        let short_id = if id.len() > 7 {
            id[..7].to_string()
        } else {
            id.clone()
        };
        Self {
            id,
            short_id,
            message,
            author,
            timestamp,
            is_head,
        }
    }

    /// Format timestamp as human-readable string
    pub fn formatted_time(&self) -> String {
        // Simple timestamp formatting
        let secs = self.timestamp / 1000;
        let mins = secs / 60;
        let hours = mins / 60;
        let days = hours / 24;

        if days > 0 {
            format!("{} days ago", days)
        } else if hours > 0 {
            format!("{} hours ago", hours)
        } else if mins > 0 {
            format!("{} mins ago", mins)
        } else {
            "just now".to_string()
        }
    }
}

/// Branch information for display
#[derive(Debug, Clone)]
pub struct BranchInfo {
    pub name: String,
    pub commit_id: String,
    pub is_current: bool,
}

/// Version control panel
pub struct VersionControlPanel {
    /// Current branch name
    current_branch: Option<String>,
    /// List of branches
    branches: Vec<BranchInfo>,
    /// Commit history
    commits: Vec<CommitInfo>,
    /// Commit message input
    commit_message: String,
    /// New branch name input
    new_branch_name: String,
    /// Whether to show branch creation dialog
    show_create_branch: bool,
    /// HEAD commit ID
    head_id: Option<String>,
    /// Whether in detached HEAD state
    is_detached: bool,
}

impl VersionControlPanel {
    /// Create a new version control panel
    pub fn new() -> Self {
        Self {
            current_branch: None,
            branches: Vec::new(),
            commits: Vec::new(),
            commit_message: String::new(),
            new_branch_name: String::new(),
            show_create_branch: false,
            head_id: None,
            is_detached: false,
        }
    }

    /// Update current branch
    pub fn set_current_branch(&mut self, branch: Option<String>) {
        self.current_branch = branch;
    }

    /// Update branches list
    pub fn set_branches(&mut self, branches: Vec<BranchInfo>) {
        self.branches = branches;
    }

    /// Update commit history
    pub fn set_commits(&mut self, commits: Vec<CommitInfo>) {
        self.commits = commits;
    }

    /// Set HEAD commit ID
    pub fn set_head(&mut self, head_id: Option<String>) {
        self.head_id = head_id;
    }

    /// Set detached HEAD state
    pub fn set_detached(&mut self, is_detached: bool) {
        self.is_detached = is_detached;
    }

    /// Show the version control panel
    pub fn show(&mut self, ctx: &egui::Context) -> Option<VersionControlEvent> {
        let mut event = None;

        egui::Window::new("📜 Version Control")
            .default_width(300.0)
            .resizable(true)
            .collapsible(true)
            .show(ctx, |ui| {
                event = self.show_content(ui);
            });

        event
    }

    /// Show panel content
    fn show_content(&mut self, ui: &mut Ui) -> Option<VersionControlEvent> {
        let mut event = None;

        // Current state
        ui.horizontal(|ui| {
            ui.label("Branch:");
            if let Some(ref branch) = self.current_branch {
                ui.label(RichText::new(branch).strong().color(Color32::GREEN));
            } else if self.is_detached {
                ui.label(RichText::new("(detached HEAD)").color(Color32::YELLOW));
            } else {
                ui.label(RichText::new("(none)").weak());
            }
        });

        if let Some(ref head) = self.head_id {
            ui.horizontal(|ui| {
                ui.label("HEAD:");
                ui.label(RichText::new(&head[..7.min(head.len())]).monospace());
            });
        }

        ui.separator();

        // Commit section
        ui.heading("Commit");
        ui.horizontal(|ui| {
            ui.label("Message:");
        });
        ui.text_edit_multiline(&mut self.commit_message);

        if ui.button("Commit").clicked() && !self.commit_message.is_empty() {
            event = Some(VersionControlEvent::Commit(self.commit_message.clone()));
            self.commit_message.clear();
        }

        ui.separator();

        // Branches section
        ui.heading("Branches");

        // Create branch button
        if ui.button("+ New Branch").clicked() {
            self.show_create_branch = true;
        }

        if self.show_create_branch {
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.new_branch_name);
                if ui.button("Create").clicked() && !self.new_branch_name.is_empty() {
                    event = Some(VersionControlEvent::CreateBranch(
                        self.new_branch_name.clone(),
                    ));
                    self.new_branch_name.clear();
                    self.show_create_branch = false;
                }
                if ui.button("Cancel").clicked() {
                    self.show_create_branch = false;
                    self.new_branch_name.clear();
                }
            });
        }

        // Branch list
        egui::ScrollArea::vertical()
            .max_height(100.0)
            .show(ui, |ui| {
                for branch in &self.branches {
                    ui.horizontal(|ui| {
                        let text = if branch.is_current {
                            RichText::new(&branch.name).strong().color(Color32::GREEN)
                        } else {
                            RichText::new(&branch.name)
                        };

                        if ui.selectable_label(branch.is_current, text).clicked()
                            && !branch.is_current
                        {
                            event = Some(VersionControlEvent::SwitchBranch(branch.name.clone()));
                        }

                        // Delete button (not for current branch)
                        if !branch.is_current {
                            if ui.small_button("🗑").clicked() {
                                event =
                                    Some(VersionControlEvent::DeleteBranch(branch.name.clone()));
                            }
                        }
                    });
                }
            });

        ui.separator();

        // History section
        ui.heading("History");

        egui::ScrollArea::vertical()
            .max_height(200.0)
            .show(ui, |ui| {
                for commit in &self.commits {
                    ui.horizontal(|ui| {
                        // Commit indicator
                        let color = if commit.is_head {
                            Color32::GREEN
                        } else {
                            Color32::GRAY
                        };
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.0, color);

                        // Commit info
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&commit.short_id).monospace().small());
                                if commit.is_head {
                                    ui.label(RichText::new("HEAD").small().color(Color32::GREEN));
                                }
                            });

                            // Truncate message if too long
                            let msg = if commit.message.len() > 40 {
                                format!("{}...", &commit.message[..40])
                            } else {
                                commit.message.clone()
                            };
                            ui.label(msg);

                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&commit.author).small().weak());
                                ui.label(RichText::new(commit.formatted_time()).small().weak());
                            });
                        });

                        // Checkout button
                        if !commit.is_head {
                            if ui.small_button("Checkout").clicked() {
                                event = Some(VersionControlEvent::Checkout(commit.id.clone()));
                            }
                        }
                    });

                    ui.add_space(4.0);
                }
            });

        event
    }
}

impl Default for VersionControlPanel {
    fn default() -> Self {
        Self::new()
    }
}

/// Events emitted by the version control panel
#[derive(Debug, Clone)]
pub enum VersionControlEvent {
    Commit(String),
    CreateBranch(String),
    SwitchBranch(String),
    DeleteBranch(String),
    Checkout(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_panel() {
        let panel = VersionControlPanel::new();
        assert!(panel.current_branch.is_none());
        assert!(panel.branches.is_empty());
        assert!(panel.commits.is_empty());
    }

    #[test]
    fn test_commit_info_formatting() {
        let commit = CommitInfo::new(
            "abc123def456".to_string(),
            "Test commit".to_string(),
            "Alice".to_string(),
            0,
            true,
        );

        assert_eq!(commit.short_id, "abc123d");
        assert_eq!(commit.formatted_time(), "just now");
    }

    #[test]
    fn test_set_branches() {
        let mut panel = VersionControlPanel::new();

        let branches = vec![
            BranchInfo {
                name: "main".to_string(),
                commit_id: "abc123".to_string(),
                is_current: true,
            },
            BranchInfo {
                name: "feature".to_string(),
                commit_id: "def456".to_string(),
                is_current: false,
            },
        ];

        panel.set_branches(branches);
        assert_eq!(panel.branches.len(), 2);
    }
}
