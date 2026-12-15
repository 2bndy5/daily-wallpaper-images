use anyhow::Result;

pub fn check_err<T>(result: Result<T>) -> Result<T> {
    if let Err(e) = &result {
        debug_print!("{e:?}");
    }
    result
}

macro_rules! debug_print {
    ($($argument:tt)*) => {{
        eprintln!($($argument)*);
    }};
}

pub(crate) use debug_print;
