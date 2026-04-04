# Handy STT API

REST API для распознавания речи (Speech-to-Text) на основе движка Handy. Работает полностью оффлайн.

В качестве вдохновения был взят проект https://github.com/cjpais/handy для распознавания.

## Модели

- **Parakeet V3** (`parakeet-tdt-0.6b-v3`) — 25 европейских языков + русский/украинский, CPU-оптимизирован
- **GigaAM V3** (`gigaam-v3-e2e-ctc`) — русский язык, быстрый и точный

## Установка и запуск

### Требования

- [Docker](https://docs.docker.com/engine/install/) и [Docker Compose](https://docs.docker.com/compose/install/)
- ~2 ГБ ОЗУ для модели Parakeet, ~1 ГБ для GigaAM

### 1. Клонирование

```bash
git clone <repository-url> handy-api
cd handy-api
```

### 2. Настройка

```bash
# Сгенерируйте API-ключ
echo "API_KEY=$(uuidgen)" > .env
```

### 3. Скачивание моделей (опционально)

Модели скачаются автоматически при первом запросе, но можно загрузить заранее:

```bash
chmod +x download-models.sh
./download-models.sh
```

### 4. Запуск

```bash
docker compose up -d --build
```

### 5. Проверка

```bash
curl -H "X-API-Key: ваш-ключ" http://localhost:3000/health
```

## Интеграция с Telegram-ботом

API поддерживает OpenAI-совместимый эндпоинт `/audio/transcriptions` с Bearer-аутентификацией, что позволяет подключить его к [opencode-telegram-bot](https://github.com/grinev/opencode-telegram-bot).

Настройте переменные окружения бота:

```
STT_API_URL=http://localhost:3000
STT_API_KEY=<ваш-API-ключ>
STT_MODEL=parakeet-tdt-0.6b-v3
```

Бот будет отправлять голосовые сообщения на распознавание и возвращать текст в чат.

## Использование

### Swagger UI

Откройте в браузере: `http://localhost:3000/swagger-ui`

### cURL примеры

```bash
# Стандартный эндпоинт
curl -H "X-API-Key: ваш-ключ" -X POST http://localhost:3000/transcribe \
  -F "audio=@test.wav"

# OpenAI-совместимый эндпоинт (для Telegram-бота)
curl -H "Authorization: Bearer ваш-ключ" -X POST http://localhost:3000/audio/transcriptions \
  -F "file=@test.ogg" -F "model=parakeet"
```

## API

### GET /health

Проверка состояния сервера.

### GET /models

Список доступных моделей и их статус загрузки.

### POST /models/{model_id}/download

Скачать модель (~456 МБ для Parakeet, ~151 МБ для GigaAM).

### POST /transcribe

Распознать речь из аудиофайла. Поддерживаемые форматы: **WAV, MP3, OGG, FLAC, AAC, M4A, OPUS**

Возвращает: `{"text": "...", "model": "...", "duration_ms": ...}`

### POST /audio/transcriptions

OpenAI-совместимый эндпоинт. Принимает `file` в multipart/form-data.

Возвращает: `{"text": "..."}`

### Swagger/OpenAPI

Интерактивная документация доступна по адресу `/swagger-ui`.
Спецификация OpenAPI JSON: `/api-docs/openapi.json`.

## Параметры запуска

```
--host <HOST>          Адрес сервера (по умолчанию 0.0.0.0)
--port <PORT>          Порт (по умолчанию 3000)
--models-dir <DIR>     Директория для хранения моделей
--model <MODEL_ID>     ID модели для загрузки при старте
```

## Переменные окружения

| Переменная | Описание | По умолчанию |
|---|---|---|
| `API_KEY` | Ключ для доступа к API | Генерируется автоматически |
| `ORT_LIB_LOCATION` | Путь к библиотеке ONNX Runtime | `/opt/onnxruntime/lib` |

## Требования к аудио

- Формат на входе: любой (WAV, MP3, OGG, FLAC, AAC, M4A, OPUS)
- Автоматическая конвертация в **mono 16kHz float32**
- Стерео микшируется в моно
- Частота дискретизации ресемплируется до 16kHz
