"""ClownMDEmu build inputs for Digamma's static PS5 build."""


def sources():
    return [("cores/genesis/genesis.c", []), ("cores/genesis/vendor/unity.c", ["-DNDEBUG"])]
