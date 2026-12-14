//! 屏幕现在是不是黑的。
//!
//! 菜单栏只有在屏幕亮着的时候才看得见。屏幕关着的时候画上去的图没有人看到，
//! 但每一次都要付一遍「换一张状态栏图片」的钱：解一遍 Auto Layout、重绘、
//! 提交 CoreAnimation 事务，再把快照同步给菜单栏——本机量到一次约 8.3 毫秒。
//! 所以画之前先问一句屏幕还在不在。
//!
//! 这个模块只回答这一个问题，不缓存、也不知道谁在用它：问一次就是一次
//! 系统调用，调用它的人一秒才问一次。

/// 屏幕关着吗。
///
/// macOS 上「关着」就是显示器睡了。其他平台没有这个概念，一律当作亮着：
/// 宁可多画一次，也不能让菜单栏上的测速停在某个数字上不动。
#[cfg(not(target_os = "macos"))]
pub fn is_asleep() -> bool {
    false
}

#[cfg(target_os = "macos")]
pub fn is_asleep() -> bool {
    // The display the menu bar is on, and whether it is asleep.
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayIsAsleep(display: u32) -> i32;
    }
    // SAFETY: 两个函数都只读系统的显示状态，不写任何东西，
    // 也不要求调用前做别的准备。
    unsafe { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
}

#[cfg(test)]
mod tests {
    use super::is_asleep;

    /// 问得出一个答案，问不出别的东西来。
    ///
    /// 屏幕现在是什么状态不受测试控制（CI 上的机器多半是黑的），所以这里
    /// 只看它答得出来：答不出来会 panic 或者死等，那才是要拦的。
    #[test]
    fn the_question_has_an_answer() {
        let _ = is_asleep();
    }

    /// 没有屏幕休眠这个概念的系统上，屏幕永远是亮着的。
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_screen_of_another_system_is_awake() {
        assert!(!is_asleep());
    }
}
