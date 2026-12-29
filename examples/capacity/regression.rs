pub fn slots(priority: bool) -> u64 {
    if priority { 16 } else { 9 }
}
