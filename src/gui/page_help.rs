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
  · 查看 hosts 文件 (可用记事本直接编辑) 与环境变量\r
\r
【启动项】\r
  · Autoruns 风格枚举: 注册表 Run/RunOnce (含禁用镜像键, 12 处) / 启动文件夹 (.disabled) /\r
    计划任务 (登录·启动触发) / 自动启动服务与驱动 / Chrome·Edge 扩展 (只读)\r
  · 一键启用/禁用: 注册表值在 Run ↔ RunDisabled 间搬移, 文件夹项改名, 任务走 schtasks, 服务改启动类型\r
  · 类别下拉筛选; 删除前二次确认 (服务与扩展不可删)\r
\r
【已安装】\r
  · 枚举卸载注册表项 (名称/版本/发布者/预估大小/卸载命令)\r
  · 选中后可启动其卸载程序\r
\r
【网络工具】\r
  · Ping: ICMP 回显 ×4，输出逐次延迟与丢包/最短/平均/最长统计 (仅 IPv4)\r
  · DNS 查询: A / AAAA / CNAME / MX / TXT 记录 (DnsQuery_W，绕过缓存)\r
\r
【文件搜索】\r
  · 大文件: 按大小阈值 (MB) 扫描目录, 结果按大小降序, 双击用资源管理器定位\r
  · 按名搜索: 文件名包含关键字 (不区分大小写)\r
\r
【用户账户】\r
  · 本地用户列表 (账户/状态/描述), 新建、禁用/启用、修改密码、删除 (netapi32, 需管理员)\r
  · 本地组成员管理: 查询组成员、加入成员 (用户名或 域\\用户名)、移除成员\r
\r
【隐私清理】\r
  · 10 类痕迹一键清理: 最近文档、运行对话框、地址栏、文件对话框历史、剪贴板、\r
    临时 Internet 文件、系统临时文件、回收站、跳转列表、DNS 缓存\r
  · 勾选后可先“扫描所选”估算条目, “立即清理”二次确认后执行并逐项报告结果\r
  · 清空剪贴板时, 本程序的剪贴板历史一并清空 (隐私联动)\r
\r
【错误代码】 (v0.2)\r
  · 输入十进制 / 0x 十六进制错误码, 解析类别并给出说明\r
  · 0x8007xxxx 自动剥低 16 位按 Win32 查; NTSTATUS 经 ntdll!RtlNtStatusToDosError\r
    转换后再 FormatMessage (该路径待真机实测, 见 README)\r
\r
【文本工具】 (v0.2)\r
  · 文本 SHA-256 (UTF-8 字节) / Base64 编码·解码 (手写 RFC 4648)\r
  · UUID v4 与密码生成: 随机源一律 BCryptGenRandom + 拒绝采样 (无偏), 不落盘不进日志\r
\r
【剪贴板】 (v0.2)\r
  · 仅存内存: 最多 50 条 × 4KB 文本, 关闭程序即消失, 绝不写入磁盘\r
  · 自动跳过密码管理器等标记的排除格式 (Exclude / ViewerIgnore / CanInclude=0)\r
  · 双击一条复制回剪贴板; “清空剪贴板+历史”用于离开前彻底清除\r
\r
【Hosts 规则】 (v0.2)\r
  · 可视化启停 (行首 #)、增删、分组 (# [group:名称]); 保存保留原始行与注释\r
  · 保存需管理员 (非提权时按钮置灰), 成功后自动 DnsFlushResolverCache\r
  · 注意: Defender “HostsFileHijack” 行为规则可能拦截非标准写入 — 若保存失败请\r
    检查 Defender 勒索软件防护/受控文件夹访问设置, 或临时用记事本编辑\r
\r
【定时关机】 (v0.2)\r
  · 关机/重启倒计时, 本程序自行每秒计时; 取消 = 停自己的计时器, 无系统任务残留\r
  · 触发前自动启用 SeShutdownPrivilege; 有进行中的扫描任务会先询问\r
  · 默认等待无响应程序 (EWX_FORCEIFHUNG); “强制”需显式勾选 (EWX_FORCE)\r
\r
【通用】 (v0.2)\r
  · 长操作 (Ping/端口/文件搜索) 在后台线程执行: 可取消、有进度、不冻结界面\r
  · 任意列表右键: 复制为 TSV / 另存为 CSV (UTF-8 BOM, Excel 友好)\r
  · 侧栏底部: 任务状态、取消按钮、以管理员运行 (按需 UAC, 不常驻提权)\r
  · 运行日志: %TEMP%\\toolrs\\log.txt (1MB 轮转; 不记剪贴板/密码/敏感内容)\r
\r
提示:\r
  · 所有页面的错误都会以对话框提示，不会闪退\r
  · 截图保存默认为 PNG — 无损且体积小\r
\r
版本: ToolRS 0.2.0  |  构建: Rust + Win32 API (零第三方依赖)\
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
