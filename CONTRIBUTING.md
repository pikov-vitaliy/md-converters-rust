# Contributing to MD Converters Desktop

**English** · [Русский](#участие-в-проекте)

If a document converts incorrectly, open a [bug report](https://github.com/pikov-vitaliy/md-converters-rust/issues/new/choose). Tell us which version you used, how you installed it, which format failed and what you expected the Markdown to contain. A tiny example with invented data is more useful than a full original file. For a security issue, [use the private channel](SECURITY.md).

## Change the code

1. Follow the [build instructions](docs/development.md). For a short introduction, [try a first edit](docs/rust.md).
2. Keep the change focused. For a converter fix, add a small synthetic example and a regression test that fails before the fix. Check that the input file remains unchanged.
3. For an interface change, update English and Russian labels, help and relevant guide pages. Test at a small window size in both themes. Remove private paths and document text from screenshots.
4. Run the [checks](docs/development.md#check-a-change). If you add a dependency, explain why and review its license, notices and effect on the Windows package.
5. In your pull request, describe the observed problem, your change and what you tested. Leave generated archives, executable files, caches and credentials out of Git.

The desktop code is distributed under [MIT](LICENSE). Please include only work you have permission to contribute. Third-party components retain their own [licenses](THIRD-PARTY-NOTICES.md).

## Участие в проекте

Если результат конвертации неверен, [сообщите об ошибке](https://github.com/pikov-vitaliy/md-converters-rust/issues/new/choose). Приведите версию программы, способ установки, формат, ожидаемый и полученный текст. Для примера придумайте короткий документ. Об уязвимостях сообщайте [в закрытой форме](SECURITY.md#безопасность).

[Соберите проект](docs/development.md#разработка) и попробуйте [первое изменение](docs/rust.ru.md). Для исправления конвертации добавьте проверку, которая воспроизводит исходную ошибку. Для интерфейса проверьте английские и русские подписи, справку, обе темы и небольшое окно. Если добавилась библиотека, проверьте её лицензию и уведомления.

В запросе на включение изменений опишите проблему, решение и результаты проверок. Используйте только те материалы, на которые у вас есть права. Не добавляйте личные документы, данные доступа и файлы сборки.
