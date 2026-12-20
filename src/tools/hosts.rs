//! hosts — 读取 hosts 文件

/// 读取 hosts 文件内容 (自动处理编码)
pub fn read_hosts() -> Result<String, String> {
    let path = std::env::var("SystemRoot")
        .map(|r| format!("{r}\\System32\\drivers\\etc\\hosts"))
        .unwrap_or_else(|_| r"C:\\Windows\\System32\\drivers\\etc\\hosts".into());

    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(text),
        Err(e) => match std::fs::read(&path) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e2) => Err(format!("读取 hosts 文件失败 ({path}): {e2} (初始错误: {e})")),
        },
    }
}
