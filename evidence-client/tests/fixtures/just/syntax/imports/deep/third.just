equal := "third"
only-deep := "third"

wins-equal:
    echo third

wins-over-deep:
    echo third {{ only-deep }}
