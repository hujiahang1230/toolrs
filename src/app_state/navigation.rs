//! 导航状态：当前页面、侧栏展开状态、模块展开状态、收藏与最近使用。
//!
//! 该模块只负责纯导航状态和状态转换。持久化键的写入仍由 `AppState` 的
//! 兼容方法完成，避免 UI 直接操作 `UserPreferences`。

use super::PageId;
use crate::core::settings::UserPreferences;

#[derive(Debug, Clone)]
pub struct NavigationState {
    pub current_page: PageId,
    pub sidebar_collapsed: bool,
    pub expanded_nav_group: Option<String>,
    pub nav_shortcuts_open: bool,
    pub recent_pages: Vec<PageId>,
    pub favorite_pages: Vec<PageId>,
}

impl NavigationState {
    pub fn new(prefs: &UserPreferences) -> Self {
        Self {
            current_page: PageId::Dashboard,
            sidebar_collapsed: prefs.sidebar_collapsed,
            expanded_nav_group: Some(PageId::Dashboard.group().to_string()),
            nav_shortcuts_open: false,
            recent_pages: prefs
                .recent_pages
                .iter()
                .filter_map(|key| PageId::from_key(key))
                .collect(),
            favorite_pages: prefs
                .favorite_pages
                .iter()
                .filter_map(|key| PageId::from_key(key))
                .collect(),
        }
    }

    pub fn reveal_nav_group(&mut self, page: PageId) {
        self.expanded_nav_group = Some(page.group().to_string());
    }

    /// 去重、最近在前、上限 6；返回列表是否实际改变。
    pub fn record_recent(&mut self, page: PageId) -> bool {
        let before = self.recent_pages.clone();
        self.recent_pages.retain(|p| *p != page);
        self.recent_pages.insert(0, page);
        self.recent_pages.truncate(6);
        self.recent_pages != before
    }

    pub fn clear_recent(&mut self) -> bool {
        if self.recent_pages.is_empty() {
            return false;
        }
        self.recent_pages.clear();
        true
    }

    pub fn recent_keys(&self) -> Vec<String> {
        self.recent_pages
            .iter()
            .map(|page| page.key().to_string())
            .collect()
    }

    pub fn is_favorite(&self, page: PageId) -> bool {
        self.favorite_pages.contains(&page)
    }

    pub fn toggle_favorite(&mut self, page: PageId) {
        if let Some(pos) = self.favorite_pages.iter().position(|p| *p == page) {
            self.favorite_pages.remove(pos);
        } else {
            self.favorite_pages.push(page);
        }
    }

    pub fn favorite_keys(&self) -> Vec<String> {
        self.favorite_pages
            .iter()
            .map(|page| page.key().to_string())
            .collect()
    }

    /// 恢复默认导航偏好；保留当前页和模块展开状态，与原 ResetPreferences 行为一致。
    pub fn reset_preferences(&mut self) {
        self.sidebar_collapsed = false;
        self.recent_pages.clear();
        self.favorite_pages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preferences(recent: &[&str], favorite: &[&str]) -> UserPreferences {
        let mut prefs = UserPreferences::default();
        prefs.recent_pages = recent.iter().map(|key| key.to_string()).collect();
        prefs.favorite_pages = favorite.iter().map(|key| key.to_string()).collect();
        prefs.normalized();
        prefs
    }

    #[test]
    fn restores_known_pages_and_ignores_unknown_keys() {
        let prefs = preferences(&["processes", "missing", "settings"], &["registry"]);
        let navigation = NavigationState::new(&prefs);
        assert_eq!(navigation.current_page, PageId::Dashboard);
        assert_eq!(
            navigation.recent_pages,
            vec![PageId::Processes, PageId::Settings]
        );
        assert_eq!(navigation.favorite_pages, vec![PageId::Registry]);
        assert_eq!(navigation.expanded_nav_group.as_deref(), Some("总览"));
    }

    #[test]
    fn recent_is_deduplicated_and_capped() {
        let mut navigation = NavigationState::new(&UserPreferences::default());
        for page in [
            PageId::Dashboard,
            PageId::System,
            PageId::Hardware,
            PageId::Diagnostics,
            PageId::Performance,
            PageId::Processes,
            PageId::Services,
        ] {
            navigation.record_recent(page);
        }
        assert_eq!(navigation.recent_pages.len(), 6);
        assert_eq!(navigation.recent_pages.first(), Some(&PageId::Services));
        assert!(!navigation.recent_pages.contains(&PageId::Dashboard));
        assert!(!navigation.record_recent(PageId::Services));
    }

    #[test]
    fn reset_clears_preferences_but_keeps_current_page() {
        let mut navigation = NavigationState::new(&preferences(&["processes"], &["registry"]));
        navigation.current_page = PageId::Settings;
        navigation.expanded_nav_group = Some("帮助与设置".into());
        navigation.nav_shortcuts_open = true;
        navigation.reset_preferences();
        assert_eq!(navigation.current_page, PageId::Settings);
        assert_eq!(navigation.expanded_nav_group.as_deref(), Some("帮助与设置"));
        assert!(navigation.nav_shortcuts_open);
        assert!(!navigation.sidebar_collapsed);
        assert!(navigation.recent_pages.is_empty());
        assert!(navigation.favorite_pages.is_empty());
    }
}
