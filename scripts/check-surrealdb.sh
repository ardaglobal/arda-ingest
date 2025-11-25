#!/bin/bash

# Script to check what tables and data exist in SurrealDB

set -e

# Colors for output
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Load environment variables
if [ -f .env ]; then
    export $(cat .env | grep -v '^#' | grep -v '^$' | xargs)
fi

SURREALDB_URL="https://proud-galaxy-06d1403t6pqbn8lsiermaos8os.aws-use1.surreal.cloud"
SURREALDB_NAMESPACE="local"
SURREALDB_DATABASE="taxonomy"
SURREALDB_USERNAME="admin"
SURREALDB_PASSWORD="password"

SURREALDB_DOCS_NAMESPACE="local"
SURREALDB_DOCS_DATABASE="documents"

echo -e "${BLUE}Checking SurrealDB Databases${NC}"
echo "=============================="
echo ""

# Function to check a database
check_database() {
    local namespace=$1
    local database=$2

    echo -e "${YELLOW}Database: ${namespace}/${database}${NC}"
    echo "----------------------------"

    # Get table info
    local response=$(curl -s -X POST "${SURREALDB_URL}/sql" \
        -H "Accept: application/json" \
        -H "NS: ${namespace}" \
        -H "DB: ${database}" \
        --user "${SURREALDB_USERNAME}:${SURREALDB_PASSWORD}" \
        --data-raw "INFO FOR DB;")

    # Try to extract table names
    local tables=$(echo "$response" | sed -n 's/.*DEFINE TABLE \([a-zA-Z0-9_]*\).*/\1/p' | sort -u)

    if [ -z "$tables" ]; then
        echo -e "${GREEN}✓ No tables found (database is empty)${NC}"
    else
        echo -e "${GREEN}Tables found:${NC}"
        echo "$tables" | while read -r table; do
            if [ -n "$table" ]; then
                # Count records in each table
                local count_response=$(curl -s -X POST "${SURREALDB_URL}/sql" \
                    -H "Accept: application/json" \
                    -H "NS: ${namespace}" \
                    -H "DB: ${database}" \
                    --user "${SURREALDB_USERNAME}:${SURREALDB_PASSWORD}" \
                    --data-raw "SELECT count() FROM ${table} GROUP ALL;")

                echo "  - ${table}"
                echo "    Response: ${count_response:0:200}..."
            fi
        done
    fi

    echo ""
}

# Check both databases
check_database "$SURREALDB_NAMESPACE" "$SURREALDB_DATABASE"
check_database "$SURREALDB_DOCS_NAMESPACE" "$SURREALDB_DOCS_DATABASE"

echo -e "${GREEN}=============================${NC}"
echo -e "${GREEN}Check complete!${NC}"
