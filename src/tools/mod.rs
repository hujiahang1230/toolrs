pub mod admin; // 2.2/3.5 提权检测与重启
pub mod apps;
pub mod batchrename; // v0.3 4.7 批量重命名 (预览/冲突/两阶段执行/撤销)
pub mod browsext;
pub mod cliphist; // 3.9 剪贴板历史 (仅内存)
pub mod disk;
pub mod dns;
pub mod du; // v0.3 4.2 文件夹占用分析 (基于 scan)
pub mod dup; // v0.3 4.3 重复文件查找 (三级漏斗)
pub mod env;
pub mod errcode; // 3.7 错误代码查询
pub mod filemgr; // 文件管理器: 目录枚举/排序/驱动器/复制移动/重命名
pub mod find;
pub mod hash;
pub mod hosts;
pub mod log; // 2.3 运行日志
pub mod net;
pub mod netstat;
pub mod perf; // v0.3 4.4 实时性能 + 4.5 电池
pub mod ping;
pub mod port;
pub mod privacy;
pub mod ps;
pub mod reg;
pub mod scan; // v0.3 4.1 统一扫描器 (§2.5 约定唯一实现)
pub mod shot;
pub mod shot_edit;
pub mod shutdown; // 3.11 定时关机/重启
pub mod startup;
pub mod svc;
pub mod sysinfo;
pub mod tasks;
pub mod texttool; // 3.8 文本工具
pub mod unlock; // v0.3 4.6 文件解锁 (Restart Manager)
pub mod users;
pub mod whoami;
pub mod wifi; // Native Wi-Fi 网卡、扫描、配置与连接
