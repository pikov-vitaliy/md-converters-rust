# Changes

## 1.0.4

This release fixes text that was lost, repeated or misread in several input formats. Saving, the window and the limits work as before unless listed below.

- **Word (DOCX).** Footnotes and endnotes are kept as `[^1]` notes at the end. Numbered lists outside tables become numbered Markdown lists with their levels; numbering starts at 1 and uses digits. A text box appears once: as its own paragraph, or inside its cell when it sits in a table. Rows inside content controls and cells after merged cells stay in their columns. Non-breaking hyphens are kept, rows deleted with tracked changes are left out, and bold or italic text split into several pieces no longer gets asterisks inside a word.
- **PowerPoint (PPTX).** Speaker notes follow their slide. If a slide refers to a notes file that is missing, the slide is still read and a note says so. Shapes saved in two variants appear once.
- **ODT.** Footnotes appear once, as notes at the end. Comments are left out, as in Word. Text deleted with tracked changes no longer returns, and frames are not pasted into the paragraph.
- **Spreadsheets and slide tables.** Cell values from XLSX, ODS and other workbooks, and from tables on slides, are shown as typed: `*`, `_`, `<`, `|` and `~` are no longer read as Markdown. Formulas and number formats are unchanged.
- **HTML, XHTML and XML.** The app now takes the encoding declared in the page into account, so typical correctly declared Western pages no longer turn "Café" into "Cafй". Very short pages can still be guessed wrong, see the known limits below. UTF-8 text with a few damaged bytes stays UTF-8 and gets a note when it has at least ten correct non-ASCII characters per damaged place. A separate `<pre>` block becomes a code block. Header cells inside table rows and merged cells keep every value under its header. Pages nested up to 1024 levels are read; deeper ones are refused with an explanation instead of crashing the conversion. A self-closing `<title/>` or `<script/>` in XHTML no longer hides the page text. XML with a `DOCTYPE` is shown as XML instead of being rejected, and XML with a `feed` root outside the Atom namespace is no longer treated as a feed.
- **RSS and Atom.** Each entry shows its full text, or its summary when there is no full text. Atom content marked as XHTML or text is read by its type. In Atom the entry link is the `alternate` link or a link without `rel` when the entry has one.
- **Email (EML, MSG).** In a multipart message every `text/plain` and `text/html` part that is not an attachment is read; of alternative versions of the same text one is used. If a text part cannot be decoded and no equivalent version replaces it, the app says so: in a note, or in an error when no text is left. Before, such a message could look empty. Single-byte MSG text uses the code page stored in the message when the app supports it, and Windows-1251 otherwise.
- **EPUB.** The app gives the number of chapters that the reading order lists but the book's file list does not contain, and the number of chapters without text, each with the first such chapter. This comes as a note, or in the error when the book has no text at all.
- **CSV and TSV.** A CSV file with semicolons between columns and decimal commas in numbers is split by semicolons when its data rows show it. When the first row has as many commas as semicolons, the data rows decide, and a note appears when the choice is uncertain. Cell values in CSV and TSV are shown as typed.
- **JSON and IPYNB.** Large integers and long decimals keep all their digits. A string with a null character is no longer shown like the same string without it. A notebook whose cells have a missing or non-text `source` is refused with the numbers of up to five such cells instead of losing them.
- **PDF.** Text from Chrome and Edge PDFs no longer splits numbers into separate digits or words with spaces, within a limit on how much font width data is processed per document. When the app finds damaged page content, the conversion stops with an error that names the page instead of skipping the page as a scan. Text labels inside nested forms are kept when the outer form is large.
- **Archives.** A ZIP that holds several entries with the same name gets a note that only one entry of each name was considered.
- **Window.** A small Markdown file with deeply nested quotes no longer freezes the preview. Refreshing the window no longer shows an empty queue while the app still holds the documents and edits.

### Known limits

- **Pages with a wrong encoding declaration.** Some pages declare a Western encoding, such as `windows-1252` or `iso-8859-1`, but their text is Russian in Windows-1251. Version 1.0.3 ignored declarations: every file without a byte order mark that was not valid UTF-8 was read as Windows-1251, which spoiled correctly declared Western pages: "Café" came out as "Cafй". Version 1.0.4 follows the declaration and switches to Windows-1251 only when the text clearly looks Russian. This guess is incomplete and is not developed further in 1.0.4; work on it is planned for 1.0.5. If a page comes out as a jumble of signs, fix the declaration in the file or save the file as UTF-8.
  - Russian text that 1.0.4 leaves garbled, although 1.0.3 read it correctly:
    - a short text with guillemets, dashes, `№` or no-break spaces: "«Привет»", "Он сказал: «Да» — и ушёл.", "№ 1 Иванов". A longer text with the same signs is read correctly, for example "Он сказал: «Да» — и ушёл домой, потому что работа закончилась";
    - a little Russian next to more Latin text: "Да, this is my home page", "ЦБ РФ USD EUR GBP", "При чём Windows?", "Я или Windows";
    - a very short text with one-letter words: "Я и ты";
    - capital Russian letters on a page declared as `macintosh`: "ПРИВЕТ, this is my home page";
    - in a feed with such a declaration the titles come out as signs, and a full text field of a single no-break space becomes a visible sign (`†` in `macintosh`) that is shown instead of the summary: an Atom entry with the summary "News" shows `†`.

    Russian text with English words or code, such as "Код на Python: print(x)", "Привет, this is my home page" or "Курс ЦБ РФ на сегодня: USD, EUR, GBP", is read correctly.
  - Western text that 1.0.4 takes for Russian, as 1.0.3 did with every such page: a short text where words made only of accented letters also read as Russian words, such as "Čí je to kniha? Čí je to pero?" in `windows-1250`, "Çığ riski var. Çığ tehlikesi!" in `windows-1254` or "Co to jest żółć? Gdzie powstaje i jak pomaga w trawieniu?" in `windows-1250`; a very short text of signs, such as `«é»` in `macintosh` or "Prix : €€ €€€" in `windows-1252`. Ordinary Western text, such as "Café Zürich naïve" or "Zażółć gęślą jaźń", keeps its declared encoding.
  - A file with bytes that the declared encoding cannot decode is read as UTF-8 with a notice about damaged places if it holds at least ten correct non-ASCII UTF-8 characters per damaged place, and otherwise as Windows-1251 with a notice. A file that the declared encoding decodes and that is almost entirely valid UTF-8 in the same sense keeps its declared encoding.
  - The exact rule. Here Cyrillic letters are the bytes above 0x7F that are Cyrillic letters in Windows-1251, Serbian ones included (the euro sign `€` of `windows-1252` is the byte of `Ђ`), and Latin letters are ASCII letters. A page with a Western declaration is read as Windows-1251 when three conditions hold together. First, its Cyrillic letters are at least as many as its Latin ones, or its words that read as Russian, Ukrainian or Belarusian words hold at least four letters together, repeats included; such a word has at least two letters and no Latin ones, consists of Russian, Ukrainian or Belarusian letters, has a vowel, does not end in `ъ`, and at least half of its signs are letters in the declared encoding. Second, at least three quarters of the Cyrillic letters stand in words of two or more letters without Latin letters. Third, at least 90% of the bytes above 0x7F are Cyrillic letters; every other such byte, quotes, dashes, `№` and no-break spaces included, counts against it.
- **HTML character names.** On a Western page with a Latin declaration, letters written as named characters, such as `&Auml;`, are counted as Russian letters. Such a page can then be read as Windows-1251, the way version 1.0.3 read it.
- **Very deep HTML.** Nesting deeper than 1024 levels is refused with a message. On a page nested tens of thousands of levels deep the check itself takes long: about 30 seconds for 90,000 levels, and on a busy computer the 60-second limit can stop the conversion before the message appears.
- **HTML `root` and `metadata` elements.** Their text is left out (as in 1.0.3).
- **Large HTML tables without header cells.** A table without header cells, or a table inside a table cell, is not checked against the 250,000-cell limit. The time and memory limits still apply (as in 1.0.3).
- **Very large HTML tables.** An HTML table whose grid holds more than 250,000 cells is refused with the message that the table is too large. Version 1.0.3 converted such tables. Work on it is planned for 1.0.5. Every row counts at the full width of the table, short rows included: under a header of 1000 columns, 249 rows of two cells are converted and 250 are refused, although this 17 KB file holds only 1,500 cells. Version 1.0.3 padded it to about 1 MB of empty cells.
- **Short table rows in the preview.** The preview no longer pads short table rows with empty cells, so such rows end earlier and lack borders on the right. The text and the saved Markdown are the same.
- **Table alignment.** An HTML table written without a grid can exceed the alignment width limit by at most one row.
- **Deeply nested Word and ODT tables and text boxes.** Conversion slows down as nesting grows: about 3–4 seconds for 4000 levels.
- **Footnote marks in Word and ODT.** In a document with more than 64 footnote marks, a continuation line of an indented paragraph can keep an extra backslash before a colon. The preview shows the text correctly. If a paragraph starts with typed `- `, `1. ` or `> ` followed right away by a footnote mark and a colon, the Markdown can read that line as a footnote definition: the text moves to the notes instead of staying in the paragraph.
- **CSV with commas and semicolons.** When a semicolon first appears after the first 64 data rows, the file can be split by the wrong delimiter and stop with a quote error. A quoted field that holds both a semicolon and a comma can hide decimal commas, and the file is then split by commas. A file whose first record has as many semicolons as commas, with a quoted field before a comma and a space, can stop with a quote error although commas would split it: `"id", tags;codes` followed by `"1", red;blue`. All three as in 1.0.3.
- **Atom feeds with extension fields.** A field from another namespace named `title`, `summary` or `link` can be taken instead of the entry's own field (as in 1.0.3).

### По-русски

В этой версии исправлены случаи, когда текст терялся, повторялся или читался неверно. Сохранение, окно и пределы работают как раньше, кроме названного ниже.

- **Word (DOCX).** Обычные и концевые сноски сохраняются как сноски `[^1]` в конце. Нумерованные списки вне таблиц становятся нумерованными списками Markdown с уровнями; нумерация идёт цифрами с единицы. Надпись выводится один раз: отдельным абзацем, а в таблице – в своей ячейке. Строки внутри элементов управления содержимым и ячейки после объединённых ячеек остаются в своих столбцах. Неразрывный дефис сохраняется, строки, удалённые в режиме правок, не выводятся, а полужирный или курсив, разбитый на несколько частей, больше не даёт звёздочек внутри слова.
- **PowerPoint (PPTX).** Заметки докладчика идут после своего слайда. Если слайд ссылается на файл заметок, которого нет, слайд всё равно читается, а уведомление сообщает об этом. Фигуры, сохранённые в двух вариантах, выводятся один раз.
- **ODT.** Сноски выводятся один раз, в конце. Примечания не выводятся, как и в Word. Текст, удалённый в режиме правок, больше не возвращается, а рамки не вклеиваются в абзац.
- **Таблицы книг и слайдов.** Значения ячеек XLSX, ODS и других книг, а также таблиц на слайдах выводятся как набраны: `*`, `_`, `<`, `|` и `~` больше не читаются как разметка Markdown. Формулы и форматы чисел не меняются.
- **HTML, XHTML и XML.** Программа теперь учитывает кодировку, объявленную на странице, поэтому обычные правильно объявленные западные страницы больше не превращают «Café» в «Cafй». Очень короткие страницы ещё могут быть прочитаны неверно, см. известные ограничения ниже. Текст UTF-8 с несколькими повреждёнными байтами остаётся UTF-8 и получает уведомление, если на каждое повреждённое место в нём приходится не меньше десяти правильных знаков вне ASCII. Отдельный блок `<pre>` становится блоком кода. Ячейки заголовков внутри строк и объединённые ячейки таблицы оставляют каждое значение под своим заголовком. Страницы с вложенностью до 1024 уровней читаются, а более глубокие отклоняются с объяснением вместо сбоя преобразования. Самозакрывающиеся `<title/>` и `<script/>` в XHTML больше не скрывают текст страницы. XML с `DOCTYPE` выводится как XML, а не отклоняется, а XML с корнем `feed` вне пространства имён Atom больше не считается лентой.
- **RSS и Atom.** Для каждой записи выводится полный текст, а если его нет – аннотация. Содержимое Atom с типом XHTML или text читается по своему типу. В Atom ссылка записи – ссылка `alternate` или ссылка без `rel`, если такая есть.
- **Письма (EML, MSG).** В составном письме читаются все части `text/plain` и `text/html`, которые не являются вложениями; из равнозначных версий одного текста берётся одна. Если текстовую часть не удалось декодировать и её не заменяет равнозначная версия, программа сообщает об этом: уведомлением, а если текста не осталось – ошибкой. Раньше такое письмо могло выглядеть пустым. Однобайтовый текст MSG читается в кодовой странице, указанной в письме, если программа её поддерживает, а иначе – в Windows-1251.
- **EPUB.** Программа сообщает число глав, которые есть в порядке чтения, но отсутствуют в списке файлов книги, и число глав без текста, с первой такой главой. Это приходит уведомлением, а если в книге нет текста совсем – в сообщении об ошибке.
- **CSV и TSV.** Файл CSV с точкой с запятой между столбцами и десятичными запятыми в числах делится по точке с запятой, если это видно по строкам данных. Если в первой строке запятых столько же, сколько точек с запятой, разделитель выбирается по строкам данных, а при неуверенном выборе появляется уведомление. Значения ячеек CSV и TSV выводятся как набраны.
- **JSON и IPYNB.** Большие целые числа и длинные дроби сохраняют все цифры. Строка с нулевым символом больше не выглядит так же, как та же строка без него. Блокнот, в ячейках которого нет `source` или он не текст, отклоняется с номерами не более пяти таких ячеек, а не теряет их.
- **PDF.** Текст PDF из Chrome и Edge больше не рассыпается на отдельные цифры и не рвёт слова пробелами, в пределах объёма данных о ширине шрифтов, который обрабатывается в одном документе. Если программа находит повреждённое содержимое страницы, преобразование останавливается с ошибкой, где назван номер страницы, а не пропускает страницу как скан. Текстовые подписи во вложенных формах сохраняются и при большом размере внешней формы.
- **Архивы.** Если в ZIP несколько записей с одним именем, уведомление сообщает, что из одноимённых записей учтена только одна.
- **Окно.** Небольшой файл Markdown с глубоко вложенными цитатами больше не замораживает просмотр. После обновления окна очередь больше не выглядит пустой, пока программа хранит документы и правки.

#### Известные ограничения

- **Страницы с неверно объявленной кодировкой.** Некоторые страницы объявляют западную кодировку, например `windows-1252` или `iso-8859-1`, а текст в них русский в Windows-1251. Версия 1.0.3 не учитывала объявление: любой файл без метки порядка байтов, который не был правильным UTF-8, читался как Windows-1251, из-за чего портились правильно объявленные западные страницы: «Café» превращалось в «Cafй». Версия 1.0.4 следует объявлению и переходит на Windows-1251, только когда текст явно похож на русский. Эта догадка неполная, в 1.0.4 она больше не дорабатывается, доработка запланирована на 1.0.5. Если страница вышла набором знаков, исправьте объявление в файле или сохраните файл в UTF-8.
  - Русский текст, который 1.0.4 оставляет набором знаков, хотя 1.0.3 читала его верно:
    - короткий текст с ёлочками, тире, `№` или неразрывными пробелами: `«Привет»`, `Он сказал: «Да» — и ушёл.`, «№ 1 Иванов». Текст подлиннее с теми же знаками читается верно, например `Он сказал: «Да» — и ушёл домой, потому что работа закончилась`;
    - немного русского рядом с латиницей, которой больше: «Да, this is my home page», «ЦБ РФ USD EUR GBP», «При чём Windows?», «Я или Windows»;
    - очень короткий текст с однобуквенными словами: «Я и ты»;
    - прописные русские буквы на странице, объявленной как `macintosh`: «ПРИВЕТ, this is my home page»;
    - в ленте с таким объявлением заголовки выходят набором знаков, а поле полного текста из одного неразрывного пробела становится видимым знаком (`†` в `macintosh`) и выводится вместо аннотации: запись Atom с аннотацией «News» показывает `†`.

    Русский текст с английскими словами или кодом, например «Код на Python: print(x)», «Привет, this is my home page» или «Курс ЦБ РФ на сегодня: USD, EUR, GBP», читается верно.
  - Западный текст, который 1.0.4 принимает за русский, как 1.0.3 принимала любую такую страницу: короткий текст, где слова только из букв с диакритикой читаются как русские слова, например «Čí je to kniha? Čí je to pero?» в `windows-1250`, «Çığ riski var. Çığ tehlikesi!» в `windows-1254` или «Co to jest żółć? Gdzie powstaje i jak pomaga w trawieniu?» в `windows-1250`; очень короткий текст из знаков, например `«é»` в `macintosh` или «Prix : €€ €€€» в `windows-1252`. Обычный западный текст, например «Café Zürich naïve» или «Zażółć gęślą jaźń», остаётся в объявленной кодировке.
  - Файл с байтами, которых в объявленной кодировке нет, читается как UTF-8 с уведомлением о повреждённых местах, если на каждое повреждённое место в нём приходится не меньше десяти правильных знаков UTF-8 вне ASCII, а иначе – как Windows-1251 с уведомлением. Файл, который объявленная кодировка читает без ошибок и который в том же смысле почти целиком – правильный UTF-8, остаётся в объявленной кодировке.
  - Точное правило. Здесь кириллица – байты выше 0x7F, которые в Windows-1251 кириллические буквы, в том числе сербские (знак евро `€` в `windows-1252` – байт буквы `Ђ`), а латиница – буквы ASCII. Страница с западным объявлением читается как Windows-1251, если выполнены три условия сразу. Первое: кириллических букв не меньше, чем латинских, или в словах, которые читаются как русские, украинские или белорусские, вместе набирается не меньше четырёх букв (повторы считаются); такое слово – от двух букв, без латиницы, только из русских, украинских или белорусских букв, с гласной, не кончается на `ъ`, и не меньше половины его знаков – буквы в объявленной кодировке. Второе: не меньше трёх четвертей кириллических букв стоят в словах от двух букв без латиницы. Третье: не меньше 90% байтов выше 0x7F – кириллица; все остальные такие байты, в том числе кавычки, тире, `№` и неразрывные пробелы, идут против.
- **Имена знаков HTML.** На западной странице с латинским объявлением буквы, записанные именами, например `&Auml;`, считаются русскими. Тогда страница может быть прочитана как Windows-1251, как её читала версия 1.0.3.
- **Очень глубокий HTML.** Вложенность глубже 1024 уровней отклоняется с объяснением. На странице с вложенностью в десятки тысяч уровней сама проверка идёт долго: около 30 секунд на 90 000 уровней, а на загруженном компьютере раньше объяснения может сработать предел в 60 секунд.
- **Элементы HTML `root` и `metadata`.** Их текст не выводится (как в 1.0.3).
- **Большие таблицы HTML без ячеек заголовка.** Таблица без ячеек заголовка или таблица внутри ячейки не проверяется пределом в 250 000 ячеек. Пределы времени и памяти действуют (как в 1.0.3).
- **Очень большие таблицы HTML.** Таблица HTML, в сетке которой больше 250 000 ячеек, отклоняется с сообщением, что таблица слишком велика. Версия 1.0.3 такие таблицы преобразовывала. Доработка запланирована на 1.0.5. Каждая строка считается по полной ширине таблицы, в том числе короткая: под заголовком из 1000 столбцов 249 строк по две ячейки преобразуются, 250 – отклоняются, хотя в этом файле на 17 КБ всего 1500 ячеек. Версия 1.0.3 дополняла его примерно до 1 МБ пустых ячеек.
- **Короткие строки таблиц в просмотре.** Просмотр больше не дополняет короткие строки таблиц пустыми ячейками: такие строки заканчиваются раньше, справа у них нет рамок. Текст и сохранённый Markdown те же.
- **Выравнивание таблиц.** Таблица HTML без сетки может превысить предел ширины выравнивания не больше чем на одну строку.
- **Глубоко вложенные таблицы и надписи Word и ODT.** Чем глубже вложенность, тем медленнее преобразование: около 3–4 секунд на 4000 уровней.
- **Отметки сносок Word и ODT.** В документе, где больше 64 отметок сносок, в строке продолжения абзаца с отступом перед двоеточием может остаться лишняя обратная косая черта. В просмотре текст виден правильно. Если абзац начинается с набранных `- `, `1. ` или `> `, а сразу за ними идут отметка сноски и двоеточие, Markdown может принять эту строку за текст сноски: он окажется среди сносок, а не в абзаце.
- **CSV с запятыми и точками с запятой.** Если точка с запятой впервые встречается после первых 64 строк данных, файл может быть разделён не тем знаком и остановиться на ошибке кавычек. Поле в кавычках, где есть и точка с запятой, и запятая, может скрыть десятичные запятые, и тогда файл делится по запятым. Файл, где в первой записи точек с запятой столько же, сколько запятых, а перед запятой с пробелом стоит поле в кавычках, может остановиться на ошибке кавычек, хотя запятые разделили бы его верно: `"id", tags;codes`, затем `"1", red;blue`. Все три случая – как в 1.0.3.
- **Ленты Atom с полями расширений.** Поле другого пространства имён с именем `title`, `summary` или `link` может быть взято вместо собственного поля записи (как в 1.0.3).

## 1.0.3

- Install for your Windows account and choose shortcuts in Start, on the desktop or both. The portable ZIP and npm launcher are still available.
- If a combined Markdown file is too large or cannot be saved, the message stays on screen. You can still save the documents separately.
- Updated PDF text extraction and removed the unmaintained `ttf-parser` dependency.
- The release tools now support Authenticode signing. The installer and app in 1.0.3 are unsigned.

### По-русски

- Установите программу для своей учётной записи Windows. Выберите ярлыки в меню «Пуск», на рабочем столе или в обоих местах. Можно по-прежнему использовать ZIP или npm.
- Если общий файл Markdown слишком большой или его не удалось записать, причина остаётся на экране. Документы можно сохранить по отдельности.
- Обновили обработку текста PDF и убрали библиотеку `ttf-parser`, которую перестали поддерживать.
- При подготовке выпуска теперь можно подписать программу и установщик через Authenticode. Версия 1.0.3 выходит без цифровой подписи.

## 1.0.2

- The highlighted button shows how many Markdown files are ready to save. Check the destination below it or click the folder to change it before writing.
- Select the error count to visit each affected file. If an individual document fails to save, the message stays above its preview.
- The startup instructions cover local and global npm installs, desktop shortcuts and the Start menu.

### По-русски

- На выделенной кнопке видно, сколько файлов Markdown можно сохранить. Под ней указана папка. Нажмите на неё, чтобы выбрать другую до записи.
- По счётчику ошибок можно перейти к каждому проблемному файлу. Если не удалось сохранить отдельный документ, объяснение останется над текстом.
- В инструкциях появился запуск после локальной и глобальной установки через npm, а также создание ярлыков на рабочем столе и в меню «Пуск».

## 1.0.1

- The npm archive now has a single [README](README.md). English comes first, with the [Russian guide](README.md#русский) below. The package description and keywords identify the supported document formats.
- The guide shows the Windows app, how to install by package name, how to open the ZIP and how to check a conversion against a sample. For npm 12, install the downloaded archive locally if installing by URL fails.
- The release checks reject competing README files and verify the language order. Document conversion is unchanged.

### Изменения в 1.0.1

- В архиве npm остался один [README](README.md). Сначала идёт английское описание, затем [русское](README.md#русский). В описание пакета и ключевые слова добавлены названия форматов.
- В инструкции есть снимки окна, установка по имени пакета, запуск из ZIP и учебный пример. Для npm 12 описана установка из скачанного архива на случай ошибки при установке по ссылке.
- При сборке проверяются количество файлов README и порядок языков. Логика преобразования документов осталась прежней.

## 1.0.0

First public Windows x64 release of MD Converters Desktop, developed from the Listok prototype.

- Convert files from the desktop, paste a note or open a sample lesson. The [format list](README.md#supported-inputs) covers 28 file extensions.
- Edit Markdown beside its preview. Save documents separately or combine the queue into one numbered Markdown file. Existing file names get a numeric suffix.
- English is the default when no language preference is saved. Select **RU** to switch to Russian. The app remembers the language, theme and metadata choice. Older Listok preferences still work.
- Review conversion errors, retry files after a correction and read the built-in guide with F1.
- Choose the portable ZIP or the separate `md-converters-rust` npm launcher. Both include the same executable, license texts and a CycloneDX component inventory. Version 1.0.0 is unsigned.

See [known limits](docs/guide.md#limits), including text-only PDF conversion, preview size and export limits.

### Изменения в 1.0.0

Первый публичный выпуск MD Converters Desktop для Windows x64 на основе прототипа «Листок».

- Поддерживаются файлы с [28 расширениями](README.ru.md#поддерживаемые-форматы), текст из буфера обмена и учебный пример.
- Markdown можно редактировать рядом с предпросмотром. Результаты сохраняются отдельно или в общем файле с нумерацией. При совпадении имён программа добавляет номер.
- Если язык ещё не выбран, программа откроется на английском. Кнопка **RU** включает русский. Настройки языка, темы и метаданных сохраняются. Прежние настройки «Листка» совместимы.
- После исправления файла можно повторить преобразование. Справка открывается по F1.
- В ZIP и npm-пакете `md-converters-rust` один и тот же EXE, тексты лицензий и перечень компонентов CycloneDX. Исполняемый файл версии 1.0.0 без цифровой подписи.

[Ограничения](docs/guide.ru.md#ограничения) и [проверка результата](docs/guide.ru.md#что-проверить-в-результате)
