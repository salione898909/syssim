variable "region" {
  type    = string
  default = "us-central1"
}

variable "cluster_name" {
  type    = string
  default = "flash-sale"
}

variable "environment" {
  type    = string
  default = "production"
}

variable "project_id" {
  type = string
}

variable "db_password" {
  type      = string
  sensitive = true
  nullable  = false
}
