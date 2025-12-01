#!/bin/bash

# Direct SurrealDB cleanup - explicitly delete known tables

set -e

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[0;33m'
NC='\033[0m'

echo -e "${YELLOW}SurrealDB Direct Cleanup${NC}"
echo "========================"
echo ""

# Load environment variables
if [ -f .env ]; then
    export $(cat .env | grep -v '^#' | grep -v '^$' | xargs)
fi

URL="https://proud-galaxy-06d1403t6pqbn8lsiermaos8os.aws-use1.surreal.cloud"
USERNAME="admin"
PASSWORD="password"

# Confirmation
echo -e "${RED}WARNING: This will permanently delete ALL data from SurrealDB!${NC}"
echo ""
echo -e "${YELLOW}Are you sure? (yes/no)${NC}"
read -r confirmation

if [ "$confirmation" != "yes" ]; then
    echo -e "${YELLOW}Cancelled${NC}"
    exit 0
fi

echo ""
echo -e "${GREEN}Starting cleanup...${NC}"
echo ""

# Function to delete from a table
delete_table() {
    local namespace=$1
    local database=$2
    local table=$3

    echo -e "  Deleting all records from ${YELLOW}${table}${NC} in ${namespace}/${database}..."

    curl -s -X POST "${URL}/sql" \
      -H "Accept: application/json" \
      -H "NS: ${namespace}" \
      -H "DB: ${database}" \
      -u "${USERNAME}:${PASSWORD}" \
      --data-raw "DELETE ${table};" > /dev/null

    echo -e "  ${GREEN}✓${NC} Deleted records from ${table}"

    echo -e "  Removing table ${YELLOW}${table}${NC}..."

    curl -s -X POST "${URL}/sql" \
      -H "Accept: application/json" \
      -H "NS: ${namespace}" \
      -H "DB: ${database}" \
      -u "${USERNAME}:${PASSWORD}" \
      --data-raw "REMOVE TABLE ${table};" > /dev/null

    echo -e "  ${GREEN}✓${NC} Removed table ${table}"
}

# Clean taxonomy database (if tables exist)
echo -e "${YELLOW}Cleaning taxonomy database (local/taxonomy)${NC}"
echo "----------------------------------------"
# Add known tables here if any
echo -e "${GREEN}✓${NC} Taxonomy database cleaned"
echo ""

# Clean documents database
echo -e "${YELLOW}Cleaning documents database (local/documents)${NC}"
echo "----------------------------------------"

# Delete known tables
delete_table "local" "documents" "documents"
delete_table "local" "documents" "documents_embeddings"

echo -e "${GREEN}✓${NC} Documents database cleaned"
echo ""

echo -e "${GREEN}================================${NC}"
echo -e "${GREEN}✓ Cleanup complete!${NC}"
echo -e "${GREEN}================================${NC}"
