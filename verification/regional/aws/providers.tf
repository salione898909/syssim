terraform {
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "= 5.82.2"
    }
  }
}

provider "aws" {
  region = var.region
  default_tags {
    tags = { Environment = var.environment }
  }
}
provider "aws" {
  alias  = "rep1"
  region = "us-east-1"
  default_tags {
    tags = { Environment = var.environment }
  }
}

provider "aws" {
  alias  = "rep2"
  region = "eu-west-1"
  default_tags {
    tags = { Environment = var.environment }
  }
}
