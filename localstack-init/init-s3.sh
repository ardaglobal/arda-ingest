#!/bin/bash

# Create S3 bucket for document uploads
awslocal s3 mb s3://arda-documents
echo "Created S3 bucket: arda-documents"

# List buckets to confirm
awslocal s3 ls
