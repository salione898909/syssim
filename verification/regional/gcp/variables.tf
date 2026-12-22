variable "region" {
  type    = string
  default = "us-west2"
}

variable "cluster_name" {
  type    = string
  default = "shop"
}

variable "environment" {
  type    = string
  default = "production"
}

variable "project_id" {
  type = string
}


variable "n1_image" {
  type = string
}

variable "n2_image" {
  type = string
}
