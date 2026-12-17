pub fn double(value: u32) -> u32 {
    value * 2
}

#[cfg(test)]
mod unit {
    #[test]
    fn shared() {
        assert_eq!(super::double(2), 4);
    }

    #[test]
    fn lib_only() {}
}

// Raw identifiers: a reserved word stays raw at runtime; a redundant raw
// spelling prints plainly. `gen` is reserved from edition 2024.
#[cfg(test)]
mod r#type {
    #[test]
    fn r#match() {}

    #[test]
    fn r#ordinary() {}

    #[test]
    fn r#gen() {}
}

#[cfg(test)]
mod r#plain {
    #[test]
    fn r#async() {}
}
