# frozen_string_literal: true

require "dotenvx"

module Dotenvx
  # Key operations shared with the CLI. These methods never read files or ENV.
  module Primitives
    def self.keypair(algorithm: "secp256k1")
      JSON.parse(Native::Primitives.keypair(algorithm))
    end

    def self.derive(private_key)
      Native::Primitives.derive(private_key)
    end

    def self.encrypt(public_key, plaintext)
      Native::Primitives.encrypt(public_key, plaintext)
    end

    def self.decrypt(private_key, ciphertext)
      Native::Primitives.decrypt(private_key, ciphertext)
    end

    def self.public_key_algorithm(public_key)
      Native::Primitives.public_key_algorithm(public_key)
    end
  end
end
