.PHONY: help build build-amd64 build-arm64 build-multi push push-amd64 push-arm64 push-multi login clean clear-db db-reset

# Configuration
IMAGE_NAME := ghcr.io/ardaglobal/arda-ingest
VERSION ?= latest
PLATFORMS := linux/amd64,linux/arm64

# Colors for output
GREEN := \033[0;32m
YELLOW := \033[0;33m
NC := \033[0m # No Color

help: ## Show this help message
	@echo "$(GREEN)ARDA Ingestion Docker Build & Push$(NC)"
	@echo ""
	@echo "Available targets:"
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "  $(YELLOW)%-20s$(NC) %s\n", $$1, $$2}'

login: ## Login to GitHub Container Registry
	@echo "$(GREEN)Logging in to GHCR...$(NC)"
	@echo "$(GITHUB_TOKEN)" | docker login ghcr.io -u $(GITHUB_USER) --password-stdin

build: build-multi ## Build multi-arch image (default)

build-local: ## Build image for local architecture only
	@echo "$(GREEN)Building for local architecture...$(NC)"
	docker build -t $(IMAGE_NAME):$(VERSION) .

build-amd64: ## Build AMD64 image
	@echo "$(GREEN)Building AMD64 image...$(NC)"
	docker buildx build \
		--platform linux/amd64 \
		-t $(IMAGE_NAME):$(VERSION)-amd64 \
		--load \
		.

build-arm64: ## Build ARM64 image
	@echo "$(GREEN)Building ARM64 image...$(NC)"
	docker buildx build \
		--platform linux/arm64 \
		-t $(IMAGE_NAME):$(VERSION)-arm64 \
		--load \
		.

build-multi: ## Build multi-arch image (amd64 + arm64)
	@echo "$(GREEN)Building multi-arch image...$(NC)"
	docker buildx build \
		--platform $(PLATFORMS) \
		-t $(IMAGE_NAME):$(VERSION) \
		--load \
		.

push: push-multi ## Push multi-arch image to GHCR (default)

push-amd64: build-amd64 ## Build and push AMD64 image
	@echo "$(GREEN)Pushing AMD64 image...$(NC)"
	docker push $(IMAGE_NAME):$(VERSION)-amd64

push-arm64: build-arm64 ## Build and push ARM64 image
	@echo "$(GREEN)Pushing ARM64 image...$(NC)"
	docker push $(IMAGE_NAME):$(VERSION)-arm64

push-multi: ## Build and push multi-arch image
	@echo "$(GREEN)Building and pushing multi-arch image...$(NC)"
	docker buildx build \
		--platform $(PLATFORMS) \
		-t $(IMAGE_NAME):$(VERSION) \
		--push \
		.

push-latest: ## Build and push as 'latest' tag
	@echo "$(GREEN)Building and pushing as latest...$(NC)"
	$(MAKE) push-multi VERSION=latest

tag: ## Tag current version as latest
	@echo "$(GREEN)Tagging $(VERSION) as latest...$(NC)"
	docker tag $(IMAGE_NAME):$(VERSION) $(IMAGE_NAME):latest
	docker push $(IMAGE_NAME):latest

inspect: ## Inspect multi-arch image manifest
	@echo "$(GREEN)Inspecting image manifest...$(NC)"
	docker buildx imagetools inspect $(IMAGE_NAME):$(VERSION)

pull: ## Pull image from GHCR
	@echo "$(GREEN)Pulling image...$(NC)"
	docker pull $(IMAGE_NAME):$(VERSION)

run: ## Run the container locally
	@echo "$(GREEN)Running container...$(NC)"
	docker-compose up -d

stop: ## Stop the container
	@echo "$(GREEN)Stopping container...$(NC)"
	docker-compose down

logs: ## Show container logs
	docker-compose logs -f arda-ingest

clean: ## Remove local images
	@echo "$(GREEN)Cleaning up local images...$(NC)"
	docker rmi $(IMAGE_NAME):$(VERSION) 2>/dev/null || true
	docker rmi $(IMAGE_NAME):$(VERSION)-amd64 2>/dev/null || true
	docker rmi $(IMAGE_NAME):$(VERSION)-arm64 2>/dev/null || true

clear-db: ## Clear all data from SurrealDB (taxonomy + documents databases)
	@echo "$(GREEN)Clearing SurrealDB databases...$(NC)"
	@bash scripts/clear-surrealdb-direct.sh

db-reset: clear-db ## Alias for clear-db
	@echo "$(GREEN)Database reset complete$(NC)"

buildx-setup: ## Setup Docker Buildx
	@echo "$(GREEN)Setting up Docker Buildx...$(NC)"
	docker buildx create --name arda-builder --use --bootstrap || true
	docker buildx inspect --bootstrap

buildx-remove: ## Remove Docker Buildx builder
	@echo "$(GREEN)Removing Docker Buildx builder...$(NC)"
	docker buildx rm arda-builder || true

# Quick commands
dev: build-local run ## Build and run locally

release: login push-multi ## Login and push multi-arch image

# Show current configuration
info: ## Show current configuration
	@echo "$(GREEN)Current Configuration:$(NC)"
	@echo "  Image Name: $(IMAGE_NAME)"
	@echo "  Version:    $(VERSION)"
	@echo "  Platforms:  $(PLATFORMS)"
	@echo ""
	@echo "$(YELLOW)Usage Examples:$(NC)"
	@echo "  make build              # Build for local arch"
	@echo "  make build-multi        # Build multi-arch"
	@echo "  make push VERSION=v1.0  # Push specific version"
	@echo "  make release            # Login and push multi-arch"

