# git-commit-msg

Rust CLI, которая предлагает сообщение коммита на английском. Она учитывает
staged- и unstaged-изменения, а также новые файлы, которые Git не игнорирует.
Сообщение печатается в stdout. Индекс Git и рабочие файлы не меняются.

## Установка

Нужны Rust с Cargo, Git, curl и jq. Собери и установи CLI из каталога проекта.

```sh
cargo install --path . --locked
```

## Использование

Создай ключ в [настройках OpenRouter](https://openrouter.ai/settings/keys).
На Linux и macOS запусти команду и вставь ключ после приглашения. Для скрытого
ввода команда использует Bash.

```sh
git-commit-msg auth
```

Ввод скрыт. Ключ сохраняется в `~/.config/git-commit-msg/openrouter-key` с правами
`0600`. Если задан абсолютный путь `XDG_CONFIG_HOME`, используется он вместо
`~/.config`. Повторный запуск `auth` заменяет сохранённый ключ. Переменная
`OPENROUTER_API_KEY` имеет приоритет над файлом.

В любом каталоге внутри Git-репозитория запусти:

```sh
git-commit-msg --preview
git-commit-msg
```

`--preview` показывает данные, которые попадут в запрос, без обращения к сети.
Обычный запуск отправляет их в OpenRouter. В контекст попадают и удалённые
строки из патча. Если в изменениях есть секреты, проверь вывод `--preview`
перед отправкой. Объём патчей ограничен, а список изменённых файлов сохраняется.

## Выбор модели

Возьми идентификатор из [каталога OpenRouter](https://openrouter.ai/models).

```sh
git-commit-msg --model google/gemini-2.5-flash-lite  # для одного запуска
git-commit-msg model google/gemini-2.5-flash-lite    # сохранить выбор
git-commit-msg model                                 # показать активную модель
```

Порядок выбора — флаг `--model`, переменная окружения `OPENROUTER_MODEL`,
сохранённая модель, затем [GPT-6 Luna](https://openrouter.ai/openai/gpt-6-luna).

## Лимит выходных токенов

```sh
git-commit-msg --max-tokens 2048  # для одного запуска
git-commit-msg max-tokens 2048    # сохранить лимит
git-commit-msg max-tokens         # показать активный лимит
```

`--max-tokens` можно использовать вместе с `--model`. Порядок выбора —
флаг, переменная окружения `OPENROUTER_MAX_TOKENS`, сохранённый лимит,
затем `512`.

Лимит покрывает ответ и у большинства провайдеров внутренние рассуждения
модели. Для DeepSeek V4.1 Flash 1017 начни с `2048`. Если ответы обрываются,
попробуй `4096`. OpenRouter считает стоимость по фактически использованным
входным и выходным токенам.
[Как учитываются токены рассуждения](https://openrouter.ai/docs/guides/best-practices/reasoning-tokens)
