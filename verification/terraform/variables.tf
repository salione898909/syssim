variable "region" {
  type    = string
  default = "us-east-1"
}

variable "cluster_name" {
  type    = string
  default = "flash-sale"
}

variable "environment" {
  type    = string
  default = "production"
}

variable "subnet_ids" {
  type = list(string)
}

variable "security_group_ids" {
  type = list(string)
}

variable "vpc_id" {
  type = string
}

variable "db_password" {
  type      = string
  sensitive = true
  nullable  = false
}
