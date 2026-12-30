-- Builds the compiler: sqlite3 kakko.db ".read build.sql"
-- Expects the static curl binary as ./curl.bin
PRAGMA page_size = 65536;

CREATE TABLE prelowered (
    version TEXT NOT NULL,
    elf     BLOB NOT NULL
);

INSERT INTO prelowered VALUES ('8.24.0', readfile('curl.bin'));

-- Flags that take their value from the next argument.
CREATE TABLE valued_flag (flag TEXT PRIMARY KEY) WITHOUT ROWID;

INSERT INTO valued_flag VALUES
    ('-I'), ('-L'), ('-D'), ('-U'), ('-l'), ('-x'), ('-include'), ('-isystem'),
    ('-iquote'), ('-imacros'), ('-MT'), ('-MF'), ('-MQ'), ('-target'), ('-arch'),
    ('-Xlinker');
