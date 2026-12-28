#[doc(hidden)]
#[macro_export]
macro_rules! __logger_fmt {
    (Auth, $fmt:literal) => {
        concat!("[auth] ", $fmt)
    };
    (Cache, $fmt:literal) => {
        concat!("[cache] ", $fmt)
    };
    (Api, $fmt:literal) => {
        concat!("[api] ", $fmt)
    };
    (Streaming, $fmt:literal) => {
        concat!("[streaming] ", $fmt)
    };
    (Lifecycle, $fmt:literal) => {
        concat!("[lifecycle] ", $fmt)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __logger_n_args {
    (u8, $($arg:expr),* $(,)?) => {{
        const N: u8 = $crate::__private::ARG_COUNT_ZERO_U8
            $(+ { let _ = stringify!($arg); $crate::__private::ARG_COUNT_STEP_U8 })*;
        N
    }};
    (usize, $($arg:expr),* $(,)?) => {{
        const N: usize = $crate::__private::ARG_COUNT_ZERO_USIZE
            $(+ { let _ = stringify!($arg); $crate::__private::ARG_COUNT_STEP_USIZE })*;
        N
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __logger_dispatch {
    ($level:expr, $fmt:expr $(, $arg:expr)* $(,)?) => {{
        const __LOGGER_N_ARGS: u8 = $crate::__logger_n_args!(u8, $($arg),*);
        const __LOGGER_BASE: usize = $crate::__private::BASE_RECORD_SIZE;

        let __logger_args = $crate::__private::__ticklog_cons!($($arg),*);
        let __logger_total_size: usize = __LOGGER_BASE
            .wrapping_add(usize::from(__LOGGER_N_ARGS))
            .wrapping_add(
                $crate::__private::LoggableArgs::args_encoded_size(&__logger_args),
            );

        $crate::__private::dispatch(
            $level,
            $fmt,
            file!(),
            line!(),
            __LOGGER_N_ARGS,
            __logger_total_size,
            $crate::__private::Backpressure::Drop,
            |__buf: &mut [u8]| {
                let mut __tag = $crate::__private::ARG_TAG_START;
                let mut __pay = usize::from(__LOGGER_N_ARGS);
                $crate::__private::LoggableArgs::write_args(
                    &__logger_args,
                    __buf,
                    &mut __tag,
                    &mut __pay,
                );
            },
        );
    }};
}

#[macro_export]
macro_rules! log {
    ($cat:ident, $level:expr, $fmt:literal $(, $arg:expr)* $(,)?) => {{
        const _: () = $crate::__private::check_fmt(
            $crate::__logger_fmt!($cat, $fmt),
            $crate::__logger_n_args!(usize, $($arg),*),
        );
        if ($crate::Category::$cat).is_enabled($level) {
            $crate::__logger_dispatch!(
                $level,
                $crate::__logger_fmt!($cat, $fmt)
                $(, $arg)*
            );
        }
    }};
}

#[macro_export]
macro_rules! log_rl {
    ($cat:ident, $level:expr, $per_second:expr, $fmt:literal $(, $arg:expr)* $(,)?) => {{
        static __LOGGER_RATE_LIMIT: $crate::RateLimit =
            $crate::RateLimit::new($per_second);
        const _: () = $crate::__private::check_fmt(
            $crate::__logger_fmt!($cat, $fmt),
            $crate::__logger_n_args!(usize, $($arg),*),
        );
        if ($crate::Category::$cat).is_enabled($level)
            && __LOGGER_RATE_LIMIT.allow()
        {
            $crate::__logger_dispatch!(
                $level,
                $crate::__logger_fmt!($cat, $fmt)
                $(, $arg)*
            );
        }
    }};
}

#[macro_export]
macro_rules! trace {
    ($cat:ident, $($rest:tt)*) => {
        $crate::log!($cat, $crate::Level::Trace, $($rest)*)
    };
}

#[macro_export]
macro_rules! debug {
    ($cat:ident, $($rest:tt)*) => {
        $crate::log!($cat, $crate::Level::Debug, $($rest)*)
    };
}

#[macro_export]
macro_rules! info {
    ($cat:ident, $($rest:tt)*) => {
        $crate::log!($cat, $crate::Level::Info, $($rest)*)
    };
}

#[macro_export]
macro_rules! warn {
    ($cat:ident, $($rest:tt)*) => {
        $crate::log!($cat, $crate::Level::Warn, $($rest)*)
    };
}

#[macro_export]
macro_rules! error {
    ($cat:ident, $($rest:tt)*) => {
        $crate::log!($cat, $crate::Level::Error, $($rest)*)
    };
}
