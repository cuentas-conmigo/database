variable "profile" {
  description = "AWS CLI profile of the hackathon account."
  type        = string
  default     = "personal"
}

variable "region" {
  type    = string
  default = "mx-central-1"
}

variable "name" {
  description = "Prefix for every resource name."
  type        = string
  default     = "pagacontufoto"
}

variable "instance_type" {
  type    = string
  default = "t4g.small"
}

variable "github_repository" {
  description = "GitHub repository (owner/name) whose production environment deploys the API."
  type        = string
  default     = "cuentas-conmigo/database"
}

variable "github_oidc_subject_prefix" {
  description = "Start of the OIDC subject GitHub sends for that repository, as `gh api repos/OWNER/REPO/actions/oidc/customization/sub` reports it (`sub_claim_prefix`). With immutable subjects it carries the owner and repository IDs."
  type        = string
  default     = "repo:cuentas-conmigo@356727576/database@1458233837"
}

variable "budget_email" {
  description = "Address that receives the monthly budget alerts."
  type        = string
  default     = "aguilablanca325@gmail.com"
}

variable "budget_usd" {
  type    = number
  default = 30
}
