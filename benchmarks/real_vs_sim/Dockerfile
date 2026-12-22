FROM python:3.12-slim
WORKDIR /app
RUN pip install --no-cache-dir "psycopg[binary,pool]==3.2.6" redis==5.2.1 gunicorn==23.0.0
COPY api.py .
CMD ["gunicorn","--bind","0.0.0.0:8000","--workers","4","--threads","8","api:app"]
