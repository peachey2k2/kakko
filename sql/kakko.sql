-- The compiler. Reads its command line from @argv.
WITH RECURSIVE
split(n, word, rest) AS (
    SELECT 0, NULL, trim(coalesce(@argv, '')) || ' '
    UNION ALL
    SELECT n + 1,
           substr(rest, 1, instr(rest, ' ') - 1),
           ltrim(substr(rest, instr(rest, ' ') + 1))
    FROM split
    WHERE trim(rest) <> ''
),
arg(n, word) AS MATERIALIZED (
    SELECT n, word FROM split WHERE n > 0
),
-- What each argument means as long as "--" has not been seen.
token(n, word, kind) AS MATERIALIZED (
    SELECT n, word, CASE
        WHEN word = '--' THEN 'end'
        WHEN word IN ('-h', '--help') THEN 'help'
        WHEN word IN ('-v', '-V', '--version') THEN 'version'
        WHEN word = '-o' THEN 'output'
        WHEN substr(word, 1, 2) = '-o' THEN 'joined output'
        WHEN word IN (SELECT flag FROM valued_flag) THEN 'valued'
        WHEN word LIKE '-_%' THEN 'flag'
        ELSE 'input'
    END
    FROM arg
),
-- state: 'flags', 'files' (after "--"), 'output' and 'valued' (value comes next),
-- 'help' and 'version' (stop here)
parse(n, state, output, inputs) AS (
    SELECT 0, 'flags', 'a.out', 0
    UNION ALL
    SELECT t.n,
           CASE
               WHEN p.state = 'files' THEN 'files'
               WHEN p.state IN ('output', 'valued') THEN 'flags'
               WHEN t.kind = 'end' THEN 'files'
               WHEN t.kind IN ('help', 'version', 'output', 'valued') THEN t.kind
               ELSE 'flags'
           END,
           CASE
               WHEN p.state = 'output' THEN t.word
               WHEN p.state = 'flags' AND t.kind = 'joined output' THEN substr(t.word, 3)
               ELSE p.output
           END,
           p.inputs + (p.state = 'files' OR (p.state = 'flags' AND t.kind = 'input'))
    FROM parse AS p JOIN token AS t ON t.n = p.n + 1
    WHERE p.state NOT IN ('help', 'version')
),
final AS MATERIALIZED (
    SELECT state, output, inputs FROM parse ORDER BY n DESC LIMIT 1
),
-- SQL has no exit(1), so errors are thrown as invalid JSON paths.
result(text) AS MATERIALIZED (
    SELECT CASE
        WHEN state = 'help' THEN
'Usage: sqlite3 kakko.db ".param set @argv ''[options] file...''" ".read kakko.sql"
The blazingly fast, ACID-compliant, O(1) C compiler written in SQL.

Options:
  -o <file>       Place the output into <file> (default: a.out)
  -O0..-O3,-Ofast Optimization level (all equally optimal)
  -Wall,-Wextra   Enable warnings (silently ignored at light speed)
  -I,-L,-D,-l     Standard preprocessor & linker flags
  -v, --version   Display compiler version information
  -h, --help      Display this information'
        WHEN state = 'version' THEN
            'kakko 0.1.0 (written in SQL, embedded curl ' || (SELECT version FROM prelowered) || ')'
        WHEN state = 'output' THEN
            json_extract('{}', 'kakko: error: missing filename after -' || substr(state, 1, 1))
        WHEN inputs = 0 THEN
            json_extract('{}', 'kakko: fatal error: no input files' || substr(state, 1, 0))
        ELSE
            -- 493 is 0755. NULL keeps a successful compile silent.
            nullif(writefile(output, (SELECT elf FROM prelowered), 493),
                   (SELECT length(elf) FROM prelowered))
    END
    FROM final
)
SELECT text FROM result WHERE text IS NOT NULL;
