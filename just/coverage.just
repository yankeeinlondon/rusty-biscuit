

# Write test coverage to lcov.info
[group("testing")]
coverage:
    @echo
    @echo -e "Writing coverage for $(sniff repo package || sniff repo package_area)"
    @echo
    @cargo llvm-cov --lcov --output-path lcov.info
