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

Если результат конвертации неверен, [сообщите об ошибке](https://github.com/pikov-vitaliy/md-converters-rust/issues/new/choose). Укажите версии программы и Windows, способ установки, формат, ожидаемый и полученный текст. Для примера придумайте короткий документ. Об уязвимостях сообщайте [в закрытой форме](SECURITY.md#безопасность).

[Соберите проект](docs/development.md#разработка) и попробуйте [первое изменение](docs/rust.ru.md). Посвятите запрос одному изменению.

1. Для исправления конвертации добавьте короткий пример и тест. Убедитесь, что до исправления он выявляет ошибку, а после него проходит. Проверьте, что исходный файл остался неизменным.
2. Обновите затронутые подписи, справку и руководство на английском и русском языках. Проверьте небольшое окно и обе темы. Уберите со снимков экрана личные пути и текст реальных документов.
3. Выполните [проверки](docs/development.md#проверка-изменений). Если добавилась библиотека, обоснуйте её выбор и проверьте лицензию, уведомления и влияние на сборку для Windows.

В запросе на включение изменений опишите проблему, решение и результаты проверок. Используйте только те материалы, на которые у вас есть права. Не добавляйте личные документы, данные доступа, кеш и файлы сборки. Код программы распространяется по [лицензии MIT](LICENSE). У [сторонних компонентов](THIRD-PARTY-NOTICES.md) свои условия.
