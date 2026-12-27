value := "v"

all: first (second "a" value) && last (second value + "b" (value)) # trailing comment
    echo all

first:

second a b:
    echo {{ a }} {{ b }}

last: \
    first
    echo last

no-body: first
