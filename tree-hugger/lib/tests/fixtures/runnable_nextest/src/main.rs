fn main() {
    println!("{}", fixture_lib::double(1));
}

#[cfg(test)]
mod unit {
    #[test]
    fn shared() {}

    #[test]
    fn bin_only() {}
}
