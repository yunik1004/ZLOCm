"""What torch.testing._internal needs of the `expecttest` package, which the image does not have: a TestCase base
class (expect-tests themselves are not run here)."""

import unittest


class TestCase(unittest.TestCase):
    pass
