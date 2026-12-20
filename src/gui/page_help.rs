//! 页面7：帮助 (功能说明)

use super::ctl;

const HELP_TEXT: &str = "\
ToolRS 工具集 — 功能说明\r
\r
【系统】\r
  · 系统信息: 操作系统、版本号、注册表记录的安装信息 (HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion)\r
  · 磁盘空间: 每个盘符的文件系统、总容量、可用空间与使用率\r
  · 当前账户: 用户名、计算机名、SID、权限组\r
\r
【进程】\r
  · 列出全部进程 (按内存占用排序)，支持按名称或 PID 过滤\r
  · “结束进程”通过 TerminateProcess 强制结束选中进程\r
\r
【服务】\r
  · 列出系统服务 (名称 / 显示名 / 状态 / 类型)，支持过滤\r
  · 查询服务详情 (可执行文件、启动类型、依赖、PID)\r
  · 启动 / 停止选中的服务 (使用 SCM，与 services.msc 一致)\r
\r
【网络】\r
  · 网卡列表: 索引、类型、状态、MAC、MTU、IP 地址 (GetIfTable / GetAdaptersAddresses)\r
  · TCP 连接表: 协议、本地/远程地址、状态、进程 (GetExtendedTcpTable)\r
  · 端口探测: 测试任意主机端口的 TCP 连通性与耗时 (connect_timeout)\r
\r
【注册表】\r
  · 输入路径打开 (支持 HKLM / HKCU / HKCR / HKU / HKCC)，双击子键进入，按钮返回上级\r
  · 查看值的类型与数据 (SZ / DWORD / QWORD / MULTI / BINARY 均已解析)\r
  · 新建字符串值与 DWORD 值、删除选中的值\r
\r
【截图】\r
  · 全屏 (所有显示器拼接) / 活动窗口 / 框选区域 / 指定显示器\r
  · 可设置延迟秒数与是否绘制鼠标指针\r
  · 预览后保存为 PNG (无损压缩) 或 BMP，或直接复制到剪贴板\r
\r
【文件】\r
  · SHA-256 文件校验 (纯 Rust 实现，无第三方依赖)\r
  · 查看 hosts 文件与环境变量\r
\r
提示:\r
  · 所有页面的错误都会以对话框提示，不会闪退\r
  · 截图保存默认为 PNG — 无损且体积小\r
\r
版本: ToolRS 0.1.0  |  构建: Rust + Win32 API (零第三方依赖)\
";

pub struct Page {
    pub ctrls: Vec<isize>,
}

impl Page {
    pub fn create(m: isize) -> Self {
        let (x, y, w, h) = (super::CX, super::CY, super::CW, super::CH);
        let edit = ctl::edit_multi(m, 0, x, y, w, h, true);
        ctl::set_text(&edit, HELP_TEXT);
        Self { ctrls: vec![edit] }
    }
}
