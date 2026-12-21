//! Маленькие примеры, на которых можно отличить потерю данных от верной таблицы.
use md_converters_rust::convert::convert;
use md_converters_rust::locale::Topic;
use md_converters_rust::preview;

fn error(ext: &str, body: &str) -> String {
    convert(ext, body.as_bytes()).unwrap_err().ru
}

fn markdown(ext: &str, body: &str) -> String {
    convert(ext, body.as_bytes()).unwrap().markdown
}

#[test]
fn missing_quote_reports_opening_line_instead_of_joining_rows() {
    for (ext, body, line) in [
        ("csv", "Имя;Город\nИван;\"Пермь\nАнна;Казань\n", 2),
        ("csv", "sep=|\r\nА|Б\r\n1|\"один\r\nдва", 3),
        ("tsv", "а\tб\r1\t\"текст\r2\tдальше", 2),
        ("csv", "A,B\n1,\"две кавычки \"\"", 2),
        ("csv", "\"Заголовок\nс переносом", 1),
        ("csv", "A,B\r\n\"одно\r\nполе\",2\r\n3,\"", 4),
    ] {
        let message = error(ext, body);
        assert!(
            message.contains("кавычк") && message.contains(&format!("строке {line}")),
            "{message}"
        );
    }
}

#[test]
fn inner_quote_pairs_do_not_replace_the_closing_quote() {
    let msg = error("csv", "Имя;Место\nИван;\"Дом \"\"Маяк\"\"");
    assert!(
        msg.contains("строке 2") && msg.contains("закрывающую кавычку"),
        "{msg}"
    );
    assert_eq!(
        markdown("csv", "Имя;Место\nИван;\"Дом \"\"Маяк\"\"\""),
        "| Имя | Место |\n| --- | --- |\n| Иван | Дом \"Маяк\" |\n"
    );
}

#[test]
fn quote_from_the_next_row_cannot_silently_finish_a_broken_cell() {
    let msg = error("csv", "Имя;Город\nИван;\"Пермь\nАнна;\"Казань\"\n");
    assert!(
        msg.contains("строке 2") && msg.contains("После закрывающей кавычки в строке 3"),
        "{msg}"
    );
    let msg = error("csv", "A,B\r\n1,\"a\"b\r\n");
    assert!(msg.contains("кавычки в строке 2"), "{msg}");
}

#[test]
fn plausible_row_inside_a_valid_cell_gets_a_hint_without_changing_the_data() {
    for (ext, input) in [
        ("csv", "A;B\n1;\"x\n2;15\"\n"),
        ("csv", "sep=;\r\nA;B\r\n1;\"x\r\n2;15\"\r\n"),
        ("tsv", "A\tB\r1\t\"x\r2\t15\"\r"),
    ] {
        let doc = convert(ext, input.as_bytes()).unwrap();
        let sep = if ext == "tsv" { '\t' } else { ';' };
        assert_eq!(
            doc.markdown,
            format!("| A | B |\n| --- | --- |\n| 1 | x<br>2{sep}15 |\n")
        );
        assert_eq!(doc.notices.len(), 1);
        assert!(doc.notices[0].ru.contains("кавычк"));
    }
    // Номер должен указывать на строку результата под заголовком.
    // CSV пропускает пустую физическую строку, но сохраняет поле с пробелом.
    for (prefix, number) in [
        (" \nA;B\n", 2),
        ("\nA;B\n", 1),
        ("A;B\n;\n", 2),
        (";\nA;B\n", 2),
        ("sep=;\nA;B\n", 1),
    ] {
        let body = format!("{prefix}1;\"x\n2;15\"");
        let doc = convert("csv", body.as_bytes()).unwrap();
        assert_eq!(doc.notices.len(), 1);
        assert!(doc.notices[0].ru.contains(&format!("№{number}.")));
        assert_eq!(
            doc.markdown.lines().nth(number + 1),
            Some("| 1 | x<br>2;15 |")
        );
    }
    let conventional = "A;B\n1;\"обычный\nперенос\"\n2;\"ещё; текст\"";
    assert!(
        convert("csv", conventional.as_bytes())
            .unwrap()
            .notices
            .is_empty()
    );
}

#[test]
fn empty_delimited_tables_are_rejected_after_decoding() {
    for (ext, body) in [
        ("csv", " \t\n"),
        ("tsv", "\t \r\n\t\u{a0}\t"),
        ("csv", "\u{feff}sep=;\r\n  ;\" \"\r\n;"),
        ("csv", "sep=,\r\n"),
        ("csv", "sep=;"),
        ("csv", "\"\",\"\"\n\"  \",\"\n\""),
        ("csv", "\n\r\n"),
        ("csv", ",,\n,,"),
    ] {
        let message = error(ext, body);
        assert!(message.contains("непуст"), "{message:?} для {body:?}");
    }
}

#[test]
fn multiline_and_escaped_quotes_keep_their_contents() {
    assert_eq!(
        markdown(
            "csv",
            "Имя;Заметка\nИван;\"строка 1\nстрока 2\"\nАнна;Казань\n"
        ),
        "| Имя | Заметка |\n| --- | --- |\n| Иван | строка 1<br>строка 2 |\n| Анна | Казань |\n"
    );
    for (ext, directive, sep) in [
        ("csv", "", ","),
        ("csv", "", ";"),
        ("csv", "sEp=|\r\n", "|"),
        ("tsv", "", "\t"),
    ] {
        let body = format!(
            "{directive}\"План\r\nна день\"{sep}Текст\r\n1{sep}\"да, \"\"ещё\"\";\r\nраз\"\r\n2{sep}\"\"\"\""
        );
        assert_eq!(
            markdown(ext, &body),
            "| План<br>на день | Текст |\n| --- | --- |\n| 1 | да, \"ещё\";<br>раз |\n| 2 | \" |\n",
            "{body:?}"
        );
    }
}

#[test]
fn short_rows_and_whitespace_after_a_closing_quote_remain_usable() {
    assert_eq!(
        markdown("csv", "A,B\n1\n"),
        "| A | B |\n| --- | --- |\n| 1 |  |\n"
    );
    for (ext, body) in [
        ("csv", "A,B\n\"текст\" \t,2\n"),
        ("csv", "A;B\n\"текст\"  ;2\n"),
        ("tsv", "A\tB\n\"текст\" \t2\n"),
    ] {
        let row = markdown(ext, body);
        assert!(
            row.starts_with("| A | B |\n| --- | --- |\n| текст"),
            "{row}"
        );
        assert!(row.ends_with("| 2 |\n"), "{row}");
    }
    let msg = error("csv", "A,B\n1,\"a\" \tx\n");
    assert!(msg.contains("кавычки в строке 2"), "{msg}");
}

#[test]
fn individual_blank_cells_zero_and_literal_quotes_are_kept() {
    assert_eq!(
        markdown("csv", ",\n,0"),
        "|  |  |\n| --- | --- |\n|  | 0 |\n"
    );
    assert_eq!(markdown("tsv", "0"), "| 0 |\n| --- |\n");
    assert_eq!(
        markdown("csv", "Экран;Размер\nНоутбук;15\""),
        "| Экран | Размер |\n| --- | --- |\n| Ноутбук | 15\" |\n"
    );
    assert_eq!(markdown("csv", "\"sep=;\""), "| sep=; |\n| --- |\n");
    assert_eq!(
        markdown("csv", "A;B;C\n1;;3\n2;\" \";0\n"),
        "| A | B | C |\n| --- | --- | --- |\n| 1 |  | 3 |\n| 2 |   | 0 |\n"
    );
    assert_eq!(
        markdown("tsv", "A\tB\n1\t15\"\n2\t\"\"\"цитата\"\"\""),
        "| A | B |\n| --- | --- |\n| 1 | 15\" |\n| 2 | \"цитата\" |\n"
    );
}

#[test]
fn csv_delimiters_in_quoted_header_and_initial_blank_lines_are_ignored() {
    let input = "\u{feff}\r\n\"Город, адрес, \"\"корпус\"\"\";Номер\r\n\"г. Уфа; центр\";0";
    assert_eq!(
        markdown("csv", input),
        "| Город, адрес, \"корпус\" | Номер |\n| --- | --- |\n| г. Уфа; центр | 0 |\n"
    );
    assert_eq!(
        markdown("csv", "Цена, руб.;Количество\n15;2"),
        "| Цена, руб. | Количество |\n| --- | --- |\n| 15 | 2 |\n"
    );
}

#[test]
fn blank_first_record_does_not_hide_the_separator_or_shift_line_numbers() {
    for body in ["   \n;;\n", " \n,\n", "\"\"\r\n;\"\"\r\n"] {
        assert!(error("csv", body).contains("непуст"));
    }
    let msg = error("csv", "  \r\nИмя;Город\r\nИван;\"Пермь\r\nПетр;Алтай\r\n");
    assert!(msg.contains("кавычк") && msg.contains("строке 3"), "{msg}");
    assert_eq!(
        markdown("csv", "\"одна, ячейка\"\r\nкод;название\r\n1;\"раз; два\""),
        "| одна, ячейка |  |\n| --- | --- |\n| код | название |\n| 1 | раз; два |\n"
    );
}

#[test]
fn infer_separator_from_a_populated_row_without_discarding_the_first_one() {
    assert_eq!(
        markdown("csv", ",\nA;B\n1;2"),
        "| , |  |\n| --- | --- |\n| A | B |\n| 1 | 2 |\n"
    );
    assert_eq!(
        markdown("csv", ";\r\nA,B\r\n1,2\r\n"),
        "| ; |  |\n| --- | --- |\n| A | B |\n| 1 | 2 |\n"
    );
    assert_eq!(
        markdown("csv", ",\n1"),
        "|  |  |\n| --- | --- |\n| 1 |  |\n"
    );
    assert_eq!(
        markdown("csv", "sep=,\n,\nA;B\n1;2"),
        "|  |  |\n| --- | --- |\n| A;B |  |\n| 1;2 |  |\n"
    );
    let message = error("csv", "  , \r\nA;B\r\n1;\"незакрыто\r\n2;15");
    assert!(message.contains("строке 3"), "{message}");
}

fn guessed(input: &str) -> bool {
    let doc = convert("csv", input.as_bytes()).unwrap();
    let hints: Vec<_> = doc
        .notices
        .iter()
        .filter(|notice| notice.ru.contains("определён неуверенно"))
        .collect();
    for hint in &hints {
        assert_eq!(
            hint.ru,
            "Разделитель CSV определён неуверенно. Если столбцы разделены неверно, добавьте первой строкой `sep=;` или `sep=,`."
        );
        assert_eq!(
            hint.en,
            "The CSV delimiter was guessed. If the columns look wrong, add `sep=;` or `sep=,` as the first line."
        );
        assert_eq!(hint.topic, Some(Topic::Table));
    }
    assert_eq!(hints.len(), doc.notices.len(), "{:?}", doc.notices);
    assert!(hints.len() <= 1);
    hints.len() == 1
}

#[test]
fn csv_semicolons_win_over_decimal_commas() {
    let header = "Цена, руб.;Сумма, руб.\n15,5;20,3\n7,0;8,25\n";
    assert_eq!(
        markdown("csv", header),
        "| Цена, руб. | Сумма, руб. |\n| --- | --- |\n| 15,5 | 20,3 |\n| 7,0 | 8,25 |\n"
    );
    assert!(!guessed(header));
    let numbers = "1,5;2,5\n3,25;4,75\n";
    assert_eq!(
        markdown("csv", numbers),
        "| 1,5 | 2,5 |\n| --- | --- |\n| 3,25 | 4,75 |\n"
    );
    assert!(!guessed(numbers));
    // Знак, проценты и пробелы по краям числа допустимы.
    assert_eq!(
        markdown("csv", "a, b;c\n -1,5 ;+2,0%\n"),
        "| a, b | c |\n| --- | --- |\n|  -1,5  | +2,0% |\n"
    );
}

#[test]
fn csv_commas_followed_by_spaces_do_not_make_the_separator_doubtful() {
    // Ухудшение 5: в каждой записи после каждой запятой пробел – это знак препинания
    // в тексте, а точек с запятой во всех записях поровну.
    let input = "Иванов, Иван Иванович;инженер\nПетров, Пётр;техник\n";
    assert_eq!(
        markdown("csv", input),
        "| Иванов, Иван Иванович | инженер |\n| --- | --- |\n| Петров, Пётр | техник |\n"
    );
    assert!(!guessed(input));
    for input in [
        // Одна запятая без пробела.
        "Иванов, Иван;инженер\nПетров,Пётр;техник\n",
        // Точек с запятой в записях не поровну.
        "a, b;c\nx, y;z;w\n",
        // После точки с запятой тоже пробел.
        "a, b; c\nx, y; z\n",
    ] {
        assert!(guessed(input), "{input:?}");
    }
    // Запятых в записи больше, чем точек с запятой: правило о пробелах не спорит со
    // счётом. Столбцы те же, что в 1.0.3, а выбор назван неуверенным.
    let input = "id, name, tags;codes\n1, Alice, red;blue\n2, Bob, green;yellow\n";
    assert_eq!(
        markdown("csv", input),
        "| id |  name |  tags;codes |\n| --- | --- | --- |\n| 1 |  Alice |  red;blue |\n| 2 |  Bob |  green;yellow |\n"
    );
    assert!(guessed(input));
    // Кавычки вокруг числа с десятичной запятой выбора не меняют.
    let mut input = String::from("Цена, руб.;Сумма, руб.\n");
    input.push_str(&"15,5;20,3\n".repeat(64));
    input.push_str("\"12,50\";\"25,00\"\n");
    let table = markdown("csv", &input);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines[0], "| Цена, руб. | Сумма, руб. |");
    assert_eq!(lines[66], "| 12,50 | 25,00 |");
    assert!(!guessed(&input));
    // Запятая внутри текста в кавычках числом быть не обязана: кавычки её защищают.
    let mut input = String::from("Цена, руб.;Сумма, руб.\n");
    input.push_str(&"15,5;20,3\n".repeat(64));
    input.push_str("\"нет, данных\";\"25,00\"\n");
    let table = markdown("csv", &input);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines[66], "| нет, данных | 25,00 |");
    assert!(!guessed(&input));
    // Разделитель, с которым кавычки не читаются, не выбирается; если подходит только
    // один, выбор не наугад и уведомления нет.
    let input = "\"a,b\";c,d,e\n\"f,g\";h,i,j\n";
    assert_eq!(
        markdown("csv", input),
        "| a,b | c,d,e |\n| --- | --- |\n| f,g | h,i,j |\n"
    );
    assert!(!guessed(input));
    // Решают все записи, а не первые 64: запись после них опровергает точку с запятой.
    let mut input = String::from("id, name, tags;codes\n");
    input.push_str(&"1, Alice, red;blue\n".repeat(64));
    input.push_str("2, Bob, green\n");
    let table = markdown("csv", &input);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 67);
    assert_eq!(lines[0], "| id |  name |  tags;codes |");
    assert_eq!(lines[2], "| 1 |  Alice |  red;blue |");
    assert_eq!(lines[66], "| 2 |  Bob |  green |");
    assert!(guessed(&input));
    // То же для правила о пробелах: запятая без пробела после первых 64 записей
    // возвращает сомнение. Без этой записи сомнения нет.
    let mut input = String::from("a, b;c\n");
    input.push_str(&"x, y;z\n".repeat(64));
    assert!(!guessed(&input));
    input.push_str("x,y;z\n");
    let table = markdown("csv", &input);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 67);
    assert_eq!(lines[0], "| a, b | c |");
    assert_eq!(lines[66], "| x,y | z |");
    assert!(guessed(&input));
    // И запись после первых 64, где точек с запятой меньше, чем в первой: правило о
    // пробелах выполнено, но число столбцов уже не одно и то же.
    let mut input = String::from("a, b;c\n");
    input.push_str(&"x, y;z\n".repeat(64));
    input.push_str("x, y\n");
    assert!(guessed(&input));
    let table = markdown("csv", &input);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines.len(), 67);
    assert_eq!(lines[0], "| a, b | c |");
    assert_eq!(lines[66], "| x, y |  |");
}

#[test]
fn csv_separator_absent_from_data_rows_is_dropped() {
    let input = "id,note;details\n1,red\n2,blue\n";
    assert_eq!(
        markdown("csv", input),
        "| id | note;details |\n| --- | --- |\n| 1 | red |\n| 2 | blue |\n"
    );
    assert!(!guessed(input));
}

#[test]
fn csv_guessed_separator_is_reported() {
    for (input, table) in [
        // Запятых в данных столько, что числа с десятичной запятой тут ни при чём.
        (
            "a,b,c;d\n1,2,3;4\n5,6,7;8\n",
            "| a | b | c;d |\n| --- | --- | --- |\n| 1 | 2 | 3;4 |\n| 5 | 6 | 7;8 |\n",
        ),
        (
            "id,name,note;details\n\"1\",red;blue\n\"2\",green;orange\n",
            "| id | name | note;details |\n| --- | --- | --- |\n| 1 | red;blue |  |\n| 2 | green;orange |  |\n",
        ),
        // Запятой в данных нет, но точка с запятой ломает кавычки заголовка.
        (
            "\"id\",name,note;details\nred;blue\n",
            "| id | name | note;details |\n| --- | --- | --- |\n| red;blue |  |  |\n",
        ),
        // В строках данных нет ни одного из двух разделителей.
        (
            "id,note;details\n1\n2\n",
            "| id,note | details |\n| --- | --- |\n| 1 |  |\n| 2 |  |\n",
        ),
        // Текст с запятой – не число.
        (
            "a,b;c\nx,y;z\n",
            "| a,b | c |\n| --- | --- |\n| x,y | z |\n",
        ),
        // Число точек с запятой в строке данных другое.
        (
            "a,b;c\n1,5;2;3\n",
            "| a,b | c |  |\n| --- | --- | --- |\n| 1,5 | 2 | 3 |\n",
        ),
    ] {
        assert_eq!(markdown("csv", input), table, "{input:?}");
        assert!(guessed(input), "{input:?}");
    }
    // Один кандидат, одна запись или директива sep: гадать не о чем.
    for input in [
        "a;b\n1;2\n",
        "a,b;c\n",
        "sep=,\na,b;c\n1,2;3\n",
        "a,b\n1;2\n",
    ] {
        assert!(!guessed(input), "{input:?}");
    }
    // Новое уведомление стоит после прежнего.
    let doc = convert("csv", "A;B,C\n1;\"x\n2;15\"\nq,w;5\n".as_bytes()).unwrap();
    assert_eq!(
        doc.markdown,
        "| A | B,C |\n| --- | --- |\n| 1 | x<br>2;15 |\n| q,w | 5 |\n"
    );
    assert_eq!(doc.notices.len(), 2, "{:?}", doc.notices);
    assert!(doc.notices[0].ru.contains("кавычки в строке данных"));
    assert!(doc.notices[1].ru.contains("определён неуверенно"));
}

#[test]
fn duplicate_points_to_the_second_name_and_not_its_value() {
    let body = "{\r\n  \"Код\":1,\r\n  \"Код\":2\r\n}";
    let msg = error("json", body);
    assert!(msg.contains("строку 3, позицию 7."), "{msg}");
}

#[test]
fn repeated_json_names_are_rejected_in_their_own_object() {
    // Указываем закрывающую кавычку второго имени в исходном тексте.
    for (body, position) in [
        (r#"[{"Код":1,"Код":2}]"#, 15),
        (r#"{"Код":1,"\u041a\u043e\u0434":2}"#, 29),
        (r#"{"вложено":[{"ключ":1,"к\u043bюч":2}]}"#, 33),
        (r#"{"x":{"🙂":false,"\ud83d\ude42":true}}"#, 30),
        (r#"{"":null,"":null}"#, 11),
        (r#"{"a":{"b":1,"b":1}}"#, 15),
    ] {
        let msg = error("json", body);
        assert!(
            msg.contains("JSON")
                && msg.contains("повтор")
                && msg.contains(&format!("строку 1, позицию {position}.")),
            "{msg}"
        );
    }
}

#[test]
fn same_name_in_separate_objects_is_fine_and_column_order_stays_the_same() {
    assert_eq!(
        markdown("json", r#"[{"Код":1,"код":0},{"Код":2,"Вид":{"Код":3}}]"#),
        "| Код | код | Вид |\n| --- | --- | --- |\n| 1 | 0 |  |\n| 2 |  | {\"Код\":3} |\n"
    );
}

#[test]
fn json_scalars_and_ranges_keep_their_meaning() {
    let input = r#"[null,true,false,-42,18446744073709551615,1.25,1e2,"строка\n\",🙂"]"#;
    let md = markdown("json", input);
    let code = md
        .strip_prefix("```json\n")
        .unwrap()
        .strip_suffix("\n```\n")
        .unwrap();
    assert_eq!(
        code,
        serde_json::to_string_pretty(&serde_json::from_str::<serde_json::Value>(input).unwrap())
            .unwrap()
    );
    assert!(error("json", "{} {}").contains("структур"));
    assert!(error("json", &"[".repeat(150)).contains("структур"));
}

#[test]
fn json_numbers_keep_their_digits() {
    assert_eq!(
        markdown(
            "json",
            r#"[{"name":"ООО Ромашка","account":40702810900000012345,"balance":1250.10}]"#
        ),
        "| name | account | balance |\n| --- | --- | --- |\n| ООО Ромашка | 40702810900000012345 | 1250.10 |\n"
    );
    assert_eq!(
        markdown(
            "json",
            r#"{"account":40702810900000012345,"wei":1000000000000000000001}"#
        ),
        "```json\n{\n  \"account\": 40702810900000012345,\n  \"wei\": 1000000000000000000001\n}\n```\n"
    );
    assert_eq!(
        markdown("json", r#"[{"sum":123456789012345.67}]"#),
        "| sum |\n| --- |\n| 123456789012345.67 |\n"
    );
    // Обычный объект с таким ключом остаётся объектом, а строка – строкой.
    assert_eq!(
        markdown("json", r#"{"$serde_json::private::Number":"12"}"#),
        "```json\n{\n  \"$serde_json::private::Number\": \"12\"\n}\n```\n"
    );
    assert_eq!(
        markdown(
            "json",
            r#"{"$serde_json::private::Number":{"a":1},"b":[2.50]}"#
        ),
        "```json\n{\n  \"$serde_json::private::Number\": {\n    \"a\": 1\n  },\n  \"b\": [\n    2.50\n  ]\n}\n```\n"
    );
    // Значение не меняется, показатель степени записывается со знаком.
    assert_eq!(
        markdown("json", "[-0, 1e2, 1E-7, 0.10]"),
        "```json\n[\n  -0,\n  1e+2,\n  1e-7,\n  0.10\n]\n```\n"
    );
    let msg = error("json", r#"{"a":1.5,"a":2}"#);
    assert!(
        msg.contains("повторяется ключ") && msg.contains("строку 1, позицию 12."),
        "{msg}"
    );
    let msg = error(
        "json",
        r#"{"$serde_json::private::Number":1,"$serde_json::private::Number":2}"#,
    );
    assert!(msg.contains("повторяется ключ"), "{msg}");
}

#[test]
fn csv_cells_stay_literal() {
    let input = "key,value\nlink,[a](b)\nsyntax,<br>\nsize,2*3*4\nname,__init__\nsnake,snake_case_name\nstatus,~old~\nent,&amp;\ndec,&#65;\nhex,&#x41;\namp,AT&T\ncode,`x`\n";
    let table = markdown("csv", input);
    assert_eq!(
        table,
        "| key | value |\n| --- | --- |\n| link | \\[a](b) |\n| syntax | \\<br> |\n| size | 2\\*3\\*4 |\n| name | \\_\\_init\\_\\_ |\n| snake | snake_case_name |\n| status | \\~old\\~ |\n| ent | \\&amp; |\n| dec | \\&#65; |\n| hex | \\&#x41; |\n| amp | AT&T |\n| code | \\`x\\` |\n"
    );
    let shown = preview::render(&table);
    for literal in [
        "[a](b)",
        "&lt;br&gt;",
        "2*3*4",
        "__init__",
        "snake_case_name",
        "~old~",
        "&amp;amp;",
        "&amp;#65;",
        "&amp;#x41;",
        "AT&amp;T",
        "`x`",
    ] {
        assert!(shown.contains(literal), "{literal}: {shown}");
    }
    for markup in ["<em>", "<strong>", "<del>", "<a ", "<code>", "<br"] {
        assert!(!shown.contains(markup), "{markup}: {shown}");
    }
    // Заголовок – такие же данные, как остальные строки. В TSV правило то же.
    assert_eq!(
        markdown("tsv", "*a*\t_b_\n&lt;\tx_1\n"),
        "| \\*a\\* | \\_b\\_ |\n| --- | --- |\n| \\&lt; | x_1 |\n"
    );
    // Перенос строки в ячейке по-прежнему становится <br>, а знак из данных – нет.
    assert_eq!(
        markdown("csv", "a;b\n1;\"x<br>\ny\"\n"),
        "| a | b |\n| --- | --- |\n| 1 | x\\<br><br>y |\n"
    );
    // Незавершённая запись сущности остаётся как есть.
    assert_eq!(
        markdown("csv", "a,b\n&amp,&;\n&#;,&#x;\n&#xZ;,R&D; x\n"),
        "| a | b |\n| --- | --- |\n| &amp | &; |\n| &#; | &#x; |\n| &#xZ; | R\\&D; x |\n"
    );
}

#[test]
fn json_table_cells_stay_literal() {
    let table = markdown(
        "json",
        r#"[{"a*b":"[a](b)","t":"<br>"},{"a*b":"~x~","t":"2*3*4"}]"#,
    );
    assert_eq!(
        table,
        "| a\\*b | t |\n| --- | --- |\n| \\[a](b) | \\<br> |\n| \\~x\\~ | 2\\*3\\*4 |\n"
    );
    let shown = preview::render(&table);
    for markup in ["<em>", "<del>", "<a ", "<br"] {
        assert!(!shown.contains(markup), "{markup}: {shown}");
    }
    assert!(shown.contains("a*b") && shown.contains("[a](b)"), "{shown}");
}

#[test]
fn json_with_nul_is_not_flattened_into_a_table() {
    assert_eq!(
        markdown("json", r#"[{"s":"a\u0000b"},{"s":"ab"}]"#),
        "```json\n[\n  {\n    \"s\": \"a\\u0000b\"\n  },\n  {\n    \"s\": \"ab\"\n  }\n]\n```\n"
    );
    assert_eq!(
        markdown("json", r#"[{"k\u0000":"v"}]"#),
        "```json\n[\n  {\n    \"k\\u0000\": \"v\"\n  }\n]\n```\n"
    );
    // Буквальные обратная косая и u0000 – обычный текст.
    assert_eq!(
        markdown("json", r#"[{"s":"a\\u0000b"}]"#),
        "| s |\n| --- |\n| a\\\\u0000b |\n"
    );
}

#[test]
fn notebook_uses_the_same_checks_and_preserves_valid_cells() {
    let msg = error("ipynb", r#"{"cells":[{"source":"а","source":"б"}]}"#);
    assert!(
        msg.contains("IPYNB") && msg.contains("повтор") && msg.contains("строку 1, позицию 32."),
        "{msg}"
    );
    assert_eq!(
        markdown("ipynb", r#"{"cells":[{"source":"а"},{"source":"б"}]}"#),
        "а\n\nб\n"
    );
}

#[test]
fn notebook_rejects_cells_without_valid_source() {
    let failure = convert(
        "ipynb",
        br#"{"cells":[{"cell_type":"markdown","source":["First",42,"Third"]},{"cell_type":"code"}]}"#,
    )
    .unwrap_err();
    assert_eq!(
        failure.ru,
        "Ошибка в IPYNB. Ячейка 1: элемент 2 поля source не является строкой. Ячейка 2: нет поля source."
    );
    assert_eq!(
        failure.en,
        "Invalid IPYNB. Cell 1: item 2 of source is not a string. Cell 2: source is missing."
    );
    assert_eq!(failure.topic, Some(Topic::Json));
    assert_eq!(
        error(
            "ipynb",
            r#"{"cells":[{"source":"ok"},{"source":7},{"source":null},{"source":{"a":1}},7]}"#
        ),
        "Ошибка в IPYNB. Ячейка 2: поле source должно быть строкой или списком строк. Ячейка 3: поле source должно быть строкой или списком строк. Ячейка 4: поле source должно быть строкой или списком строк. Ячейка 5: нет поля source."
    );
    // В сообщении не больше пяти нарушений, по одному на ячейку.
    let many = format!(r#"{{"cells":[{}]}}"#, [r#"{"source":[1,2]}"#; 7].join(","));
    assert_eq!(
        error("ipynb", &many),
        "Ошибка в IPYNB. Ячейка 1: элемент 1 поля source не является строкой. Ячейка 2: элемент 1 поля source не является строкой. Ячейка 3: элемент 1 поля source не является строкой. Ячейка 4: элемент 1 поля source не является строкой. Ячейка 5: элемент 1 поля source не является строкой."
    );
    // Строка, список строк и пустой список – допустимые значения.
    assert_eq!(
        markdown(
            "ipynb",
            r#"{"cells":[{"cell_type":"markdown","source":["First","Third"]},{"cell_type":"code","source":"x = 1"},{"source":[]}]}"#
        ),
        "FirstThird\n\n```\nx = 1\n```\n\n"
    );
}

#[test]
fn error_location_counts_characters_on_the_correct_line() {
    for (ext, body, ln, col) in [
        ("json", "{\"Test\":,}", 1, 9),
        ("json", "{\"Тест\":,}", 1, 9),
        ("json", "\u{feff}{\"Тест\":,}", 1, 9),
        ("json", "{\"🙂\":,}", 1, 6),
        ("json", "{\n   \"Сумма\":,}", 2, 12),
        ("ipynb", "{\r\n   \"Сумма\":,}", 2, 12),
        ("json", "{\"т\":й}", 1, 6),
        ("json", "{\"я\":", 1, 6),
        ("json", "{\r\n", 2, 1),
        ("xml", "<текст></а>", 1, 8),
    ] {
        let msg = error(ext, body);
        assert!(
            msg.contains(&format!("строку {ln}, позицию {col}.")),
            "{body:?}: {msg}"
        );
    }
}

#[test]
fn table_cell_limit_is_exact() {
    // 500 rows of 500 cells: exactly 250,000 cells.
    let row = format!("{}\n", vec!["1"; 500].join(","));
    let full = row.repeat(500);
    let line = format!("|{}\n", " 1 |".repeat(500));
    let rule = format!("|{}\n", " --- |".repeat(500));
    let doc = convert("csv", full.as_bytes()).unwrap();
    assert_eq!(doc.markdown.len(), 1_004_002);
    assert!(doc.markdown == format!("{line}{rule}{}", line.repeat(499)));
    assert!(doc.notices.is_empty());

    // One more row with a single cell: 250,001 cells.
    let error = convert("csv", (full + "1\n").as_bytes()).unwrap_err();
    assert_eq!(error.en, "The table exceeds 250,000 cells.");
    assert_eq!(error.ru, "В таблице больше 250 000 ячеек.");
    assert_eq!(error.topic, Some(Topic::Limits));

    // A table is as wide as its widest row. 500 rows under a heading of 500 cells take
    // 250,000 cells of the result, even though the file names only 999 of them.
    let short = "1\n".repeat(499);
    let wide = format!("{}\n{short}", vec!["1"; 500].join(","));
    let doc = convert("csv", wide.as_bytes()).unwrap();
    let rest = format!("| 1 |{}\n", "  |".repeat(499));
    assert_eq!(doc.markdown.len(), 755_001);
    assert!(doc.markdown == format!("{line}{rule}{}", rest.repeat(499)));

    // With 501 cells in the heading the same rows would take 250,500.
    let wider = format!("{}\n{short}", vec!["1"; 501].join(","));
    let error = convert("csv", wider.as_bytes()).unwrap_err();
    assert_eq!(
        error.en,
        "The table is too large. Split it into smaller parts."
    );
    assert_eq!(
        error.ru,
        "Таблица слишком велика. Разделите её на несколько частей."
    );
    assert_eq!(error.topic, Some(Topic::Limits));
}

#[test]
fn json_with_nul_in_a_later_object_is_not_flattened_into_a_table() {
    assert_eq!(
        markdown("json", r#"[{"s":"ab"},{"s":"a\u0000b"}]"#),
        "```json\n[\n  {\n    \"s\": \"ab\"\n  },\n  {\n    \"s\": \"a\\u0000b\"\n  }\n]\n```\n"
    );
    assert_eq!(
        markdown("json", r#"[{"s":"ab"},{"s":"cd"},{"a\u0000b":"x"}]"#),
        "```json\n[\n  {\n    \"s\": \"ab\"\n  },\n  {\n    \"s\": \"cd\"\n  },\n  {\n    \"a\\u0000b\": \"x\"\n  }\n]\n```\n"
    );
}

#[test]
fn csv_signed_decimal_commas_keep_semicolon_columns() {
    // Запятых в заголовке больше, чем точек с запятой: выбор по числу знаков дал бы запятую.
    let input = "Цена, руб., нетто;Сумма, руб.\n-15,5;+20,3%\n-7,0;+8,25%\n";
    assert_eq!(
        markdown("csv", input),
        "| Цена, руб., нетто | Сумма, руб. |\n| --- | --- |\n| -15,5 | +20,3% |\n| -7,0 | +8,25% |\n"
    );
    assert!(!guessed(input));
}

#[test]
fn csv_entity_like_text_stays_literal_and_is_checked_once() {
    let shown = |input: &str| preview::render(&markdown("csv", input));
    assert_eq!(
        markdown("csv", "a,b\n1,&#X41;\n"),
        "| a | b |\n| --- | --- |\n| 1 | \\&#X41; |\n"
    );
    assert!(shown("a,b\n1,&#X41;\n").contains("<td>&amp;#X41;</td>"));
    assert!(shown("a,b\n1,&#x41;\n").contains("<td>&amp;#x41;</td>"));
    assert!(shown("a,b\n1,&#65;\n").contains("<td>&amp;#65;</td>"));
    assert!(shown("a,b\n1,&amp;\n").contains("<td>&amp;amp;</td>"));
    // Знак & без записи сущности не меняется, сколько бы их ни было в ячейке.
    let query = "a=123&".repeat(80_000);
    let table = markdown("csv", &format!("id,query\n1,{query}end\n"));
    assert_eq!(
        table,
        format!("| id | query |\n| --- | --- |\n| 1 | {query}end |\n")
    );
    // Точка с запятой далеко от знака & сущность не образует.
    let far = format!("&{};", "a".repeat(64));
    assert_eq!(
        markdown("csv", &format!("a,b\n1,{far}\n")),
        format!("| a | b |\n| --- | --- |\n| 1 | {far} |\n")
    );
    assert!(
        shown(&format!("a,b\n1,{far}\n")).contains(&format!("<td>&amp;{};</td>", "a".repeat(64)))
    );
}
