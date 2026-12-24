//! 系统服务：系统信息、账户、服务、启动项、已安装软件、环境变量、Hosts 数据基础。

pub use crate::tools::apps::{collect as collect_apps, uninstall as uninstall_app, AppRow};
pub use crate::tools::hosts::{Entry as HostsEntry, parse as parse_hosts, render as render_hosts};
pub use crate::tools::startup::{
    collect as collect_startup, remove as remove_startup, set_enabled as set_startup_enabled, Cat,
    Item as StartupItem,
};
pub use crate::tools::svc::{
    collect_services, query as query_service, start as start_service, stop as stop_service, SvcRow,
};
pub use crate::tools::sysinfo::{collect as collect_sysinfo, memory_status, uptime_secs};
pub use crate::tools::users::{
    add_member, create_user, delete_user, del_member, list_groups, list_members, list_users,
    set_disabled, set_password, user_state, GroupRow, UserRow,
};
pub use crate::tools::whoami::collect as collect_whoami;
pub use crate::tools::admin::{enable_shutdown_privilege, is_elevated, restart_elevated};
pub use crate::tools::hosts::{can_write as hosts_can_write, read_hosts, save_hosts};
pub use crate::tools::env::collect as collect_env;
