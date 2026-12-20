//! hosts — 查看 hosts 文件

use crate::util::*;

pub fn run() {
    let path = std::env::var("SystemRoot")
        .map(|r| format!("{r}\\System32\\drivers\\etc\\hosts"))
        .unwrap_or_else(|_| r"C:\Windows\System32\drivers\etc\hosts".into());

    let content = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        // 可能是 UTF-16 或无 BOM；尝试按字节读取后 lossy 解码
        let bytes = std::fs::read(&path).unwrap_or_else(|e2| {
            fail(&format!("读取 hosts 文件失败 ({path}): {e2} (初始错误: {e})"))
        });
        String::from_utf8_lossy(&bytes).into_owned()
    });

    println!();
    println!("\x1b[1m== {path} ==\x1b[0m");
    let mut shown = 0;
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        println!("  {line}");
        shown += 1;
    }
    if shown == 0 {
        println!("  (无有效条目)");
    } else {
        println!();
        println!("  共 {shown} 条有效条目");
    }
    println!();
}
