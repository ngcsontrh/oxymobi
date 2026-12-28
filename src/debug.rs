//! Debug logging helpers ported from libmobi `debug.c`.

/// Print debug message when `debug_assertions` or `feature = "debug"` is enabled.
#[macro_export]
macro_rules! debug_print {
    ($($arg:tt)*) => {
        #[cfg(any())]
        {
            eprintln!($($arg)*);
        }
    };
}
