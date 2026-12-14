FROM ghcr.io/astral-sh/uv:0.11.25 AS uv
FROM python:3.12-slim-bookworm
COPY --from=uv /uv /usr/local/bin/uv
ENV UV_COMPILE_BYTECODE=1 UV_LINK_MODE=copy PYTHONDONTWRITEBYTECODE=1
WORKDIR /app
COPY pyproject.toml uv.lock ./
RUN uv sync --frozen --no-dev && useradd -r -u 10001 relayleaf && mkdir /app/data && chown relayleaf /app/data
COPY . .
USER relayleaf
EXPOSE 8080
CMD [".venv/bin/uvicorn","main:app","--host","0.0.0.0","--port","8080","--no-access-log"]
