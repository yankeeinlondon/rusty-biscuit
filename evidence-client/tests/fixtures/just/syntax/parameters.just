default-name := "x"

none:
    true

required a b:
    echo {{ a }} {{ b }}

defaults a b="two" c=default-name d=(a + b) e=`echo e` f=uppercase("f"):
    echo {{ a }}{{ b }}{{ c }}{{ d }}{{ e }}{{ f }}

exported $a $b="two":
    echo "$a $b"

plus +args:
    echo {{ args }}

star first *args="none given":
    echo {{ first }} {{ args }}

star-exported *$args:
    echo "$args"

@quiet a:
    echo {{ a }}
