#!/bin/bash

# Chesslayer 구글 드라이브 백업 스크립트

REMOTE_NAME="gdrive"
TARGET_DIR="Chesslayer-drive"

echo "📂 현재 작업 디렉토리: $(pwd)"

# 로컬 폴더가 비어있는지 확인
if [ -z "$(ls -A .)" ]; then
    echo "❌ 에러: 작업 디렉토리가 비어있습니다."
    exit 1
fi

# rclone 원격 존재 여부 확인
if ! rclone listremotes 2>/dev/null | grep -q "^${REMOTE_NAME}:"; then
    echo "⚠️ 경고: 원격 '${REMOTE_NAME}'이(가) 설정되어 있지 않습니다. 'rclone config'로 먼저 설정하세요."
    exit 1
fi

# 파일 동기화 실행
echo "🔄 구글 드라이브에 업로드 중 (--update --progress 적용)..."
rclone copy . "gdrive:Chesslayer-drive/$(basename "$(pwd)")" \
  --update \
  --progress \
  --exclude ".git/**" \
  --exclude "node_modules/**" \
  --exclude "__pycache__/**" \
  --exclude "target/**" \
  --exclude "dist/**" \
  --exclude "chess_play/**" \
  --exclude ".env" \
  --exclude ".env.*" \
  --exclude "*.pem" \
  --exclude "*.key" \


if [ $? -eq 0 ]; then
    echo "✅ 업로드 성공 완료!"
else
    echo "❌ 업로드 실패."
fi

