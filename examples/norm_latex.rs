//! 逐行读取 stdin，输出归一化结果；用于和 Python 版做批量一致性对比。
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read stdin");
        println!("{}", drafftink_contracts::norm_latex(&line));
    }
}
